//! The QEMU argument vector for one VM.
//!
//! Paths inside the bundle (`run/qmp.sock`, `disks/…`) are emitted **relative**: QEMU
//! must be started with the bundle folder as its working directory. This keeps the
//! QMP socket path short (unix socket paths are limited to ~104 bytes on macOS) and
//! the command line readable in the "Show QEMU command line" view.

use std::path::Path;

use super::AccelChoice;
use crate::config::Firmware;
use crate::host::{FirmwareInfo, FirmwareRole};
use crate::library::EFI_VARS_FILE;
use crate::{Arch, Error, Result, VmConfig};

/// QMP socket, relative to the bundle.
pub const QMP_SOCKET: &str = "run/qmp.sock";
/// QEMU writes its pid here, relative to the bundle.
pub const PIDFILE: &str = "run/qemu.pid";
/// Guest serial output, relative to the bundle (truncated on every start).
pub const SERIAL_LOG: &str = "run/serial.log";

/// Host facts the command line depends on.
#[derive(Debug, Clone)]
pub struct LaunchContext<'a> {
    /// The VM's bundle folder; QEMU runs with this as its working directory.
    pub bundle_dir: &'a Path,
    /// From [`pick_accel`](super::pick_accel).
    pub accel: AccelChoice,
    /// The edk2 firmware of the QEMU installation that will run the VM.
    pub firmware: &'a FirmwareInfo,
}

/// Builds the arguments (without the binary) to start `vm`.
pub fn build_args(vm: &VmConfig, ctx: &LaunchContext) -> Result<Vec<String>> {
    let mut a = Args::default();
    common(&mut a, vm);
    a.opt("-accel", ctx.accel.qemu_arg());
    match vm.arch {
        Arch::X86_64 => x86_64_machine(&mut a, vm, ctx)?,
        Arch::Aarch64 => aarch64_machine(&mut a, vm, ctx)?,
    }
    Ok(a.0)
}

/// An argument vector with small helpers.
#[derive(Debug, Default)]
struct Args(Vec<String>);

impl Args {
    /// Adds a flag without a value, e.g. `-nodefaults`.
    fn flag(&mut self, flag: &str) {
        self.0.push(flag.to_owned());
    }

    /// Adds a flag and its value as two arguments.
    fn opt(&mut self, flag: &str, value: impl Into<String>) {
        self.0.push(flag.to_owned());
        self.0.push(value.into());
    }
}

fn common(a: &mut Args, vm: &VmConfig) {
    a.opt(
        "-name",
        format!("{},process=jellybean-{}", escape_opt(&vm.name), vm.id),
    );
    a.opt("-uuid", vm.id.to_string());
    a.flag("-nodefaults");
    a.flag("-no-user-config");
    a.opt("-smp", vm.system.cores.to_string());
    a.opt("-m", format!("{}M", vm.system.memory_mib));
    a.opt("-qmp", format!("unix:{QMP_SOCKET},server=on,wait=off"));
    a.opt("-pidfile", PIDFILE);
    a.opt("-display", "none");
}

/// The `-cpu` model: `host` and `max` mean "the best available", which is `host`
/// on a hypervisor and `max` under TCG (where `host` does not exist).
fn cpu_model(vm: &VmConfig, ctx: &LaunchContext) -> String {
    match vm.system.cpu_model.trim() {
        "" | "host" | "max" if ctx.accel.native => "host".to_owned(),
        "" | "host" | "max" => "max".to_owned(),
        other => other.to_owned(),
    }
}

/// The machine type from the config, or `default` when it is empty.
fn machine_type<'v>(vm: &'v VmConfig, default: &'v str) -> &'v str {
    match vm.system.machine.trim() {
        "" => default,
        m => m,
    }
}

fn x86_64_machine(a: &mut Args, vm: &VmConfig, ctx: &LaunchContext) -> Result<()> {
    a.opt("-machine", machine_type(vm, "q35"));
    a.opt("-cpu", cpu_model(vm, ctx));
    match vm.system.firmware {
        Firmware::Uefi => uefi_pflash(a, vm, ctx),
        // SeaBIOS is QEMU's default x86 firmware: nothing to add.
        Firmware::Bios => Ok(()),
    }
}

fn aarch64_machine(a: &mut Args, vm: &VmConfig, ctx: &LaunchContext) -> Result<()> {
    // `highmem` puts RAM above 4 GiB and the PCIe windows high. Under hvf QEMU trims
    // the high regions to the host's IPA size itself, so it is safe on every Apple chip.
    a.opt(
        "-machine",
        format!("{},highmem=on", machine_type(vm, "virt")),
    );
    a.opt("-cpu", cpu_model(vm, ctx));
    if vm.system.firmware != Firmware::Uefi {
        return Err(Error::InvalidConfig(
            "AArch64 VMs boot with UEFI only; BIOS is an x86 option.".into(),
        ));
    }
    uefi_pflash(a, vm, ctx)?;
    // `virt` has no PS/2: keyboard and absolute pointer go over USB.
    a.opt("-device", "qemu-xhci,id=usb");
    a.opt("-device", "usb-kbd,bus=usb.0");
    a.opt("-device", "usb-tablet,bus=usb.0");
    Ok(())
}

/// edk2 as two pflash drives: the shared code image (read-only) and the VM's own
/// variable store (`efi/vars.qcow2`, created with the VM).
fn uefi_pflash(a: &mut Args, vm: &VmConfig, ctx: &LaunchContext) -> Result<()> {
    let code = ctx
        .firmware
        .get(vm.arch, FirmwareRole::Code)
        .ok_or_else(|| {
            Error::NotFound(format!(
                "The UEFI firmware for {} guests was not found in QEMU's share folder.",
                vm.arch.qemu_system_binary()
            ))
        })?;
    a.opt(
        "-drive",
        format!(
            "if=pflash,unit=0,format=raw,readonly=on,file={}",
            escape_opt(&code.to_string_lossy())
        ),
    );
    a.opt(
        "-drive",
        format!("if=pflash,unit=1,format=qcow2,file={EFI_VARS_FILE}"),
    );
    Ok(())
}

/// Escapes a value for QEMU's `key=value,key=value` option syntax (commas are doubled).
pub(crate) fn escape_opt(value: &str) -> String {
    value.replace(',', ",,")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::config::preset;
    use crate::host::Accel;
    use crate::{Arch, OsKind};

    pub(crate) fn vm(arch: Arch, os: OsKind) -> VmConfig {
        let mut vm = preset(arch, os);
        vm.id = uuid::Uuid::parse_str("6f1c2d3e-4b5a-4c6d-8e9f-0a1b2c3d4e5f").unwrap();
        vm.name = "Test, VM".into();
        vm
    }

    pub(crate) fn firmware() -> &'static FirmwareInfo {
        use crate::host::firmware::{FirmwareFile, FIRMWARE_FILES};
        static FW: std::sync::OnceLock<FirmwareInfo> = std::sync::OnceLock::new();
        FW.get_or_init(|| FirmwareInfo {
            share_dir: Some("/qemu/share".into()),
            files: FIRMWARE_FILES
                .iter()
                .map(|(arch, role, name)| FirmwareFile {
                    arch: *arch,
                    role: *role,
                    file_name: (*name).to_owned(),
                    path: Some(Path::new("/qemu/share").join(name)),
                })
                .collect(),
        })
    }

    pub(crate) fn ctx(accel: Accel) -> LaunchContext<'static> {
        LaunchContext {
            bundle_dir: Path::new("/vms/Test.jellybean"),
            accel: AccelChoice {
                accel,
                native: accel.is_hypervisor(),
                reason: String::new(),
            },
            firmware: firmware(),
        }
    }

    fn all(args: &[String], flag: &str) -> Vec<String> {
        args.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].clone())
            .collect()
    }

    fn pos(args: &[String], flag: &str) -> usize {
        args.iter()
            .position(|a| a == flag)
            .unwrap_or_else(|| panic!("{flag} missing in {args:?}"))
    }

    pub(crate) fn value<'a>(args: &'a [String], flag: &str) -> &'a str {
        &args[pos(args, flag) + 1]
    }

    #[test]
    fn common_args() {
        let mut v = vm(Arch::Aarch64, OsKind::Linux);
        v.system.cores = 3;
        v.system.memory_mib = 2048;
        let args = build_args(&v, &ctx(Accel::Hvf)).unwrap();
        assert_eq!(
            value(&args, "-name"),
            "Test,, VM,process=jellybean-6f1c2d3e-4b5a-4c6d-8e9f-0a1b2c3d4e5f"
        );
        assert_eq!(
            value(&args, "-uuid"),
            "6f1c2d3e-4b5a-4c6d-8e9f-0a1b2c3d4e5f"
        );
        assert_eq!(value(&args, "-smp"), "3");
        assert_eq!(value(&args, "-m"), "2048M");
        assert_eq!(value(&args, "-qmp"), "unix:run/qmp.sock,server=on,wait=off");
        assert_eq!(value(&args, "-pidfile"), "run/qemu.pid");
        assert_eq!(value(&args, "-display"), "none");
        assert_eq!(value(&args, "-accel"), "hvf");
        assert!(args.contains(&"-nodefaults".to_string()));
        assert!(args.contains(&"-no-user-config".to_string()));
    }

    #[test]
    fn x86_64_uefi_under_tcg() {
        let v = vm(Arch::X86_64, OsKind::Linux);
        let args = build_args(&v, &ctx(Accel::Tcg)).unwrap();
        assert_eq!(value(&args, "-machine"), "q35");
        assert_eq!(value(&args, "-cpu"), "max");
        assert_eq!(value(&args, "-accel"), "tcg,thread=multi");
        assert_eq!(
            all(&args, "-drive")[..2],
            [
                "if=pflash,unit=0,format=raw,readonly=on,file=/qemu/share/edk2-x86_64-code.fd",
                "if=pflash,unit=1,format=qcow2,file=efi/vars.qcow2",
            ]
        );
    }

    #[test]
    fn x86_64_bios_on_a_hypervisor() {
        let mut v = vm(Arch::X86_64, OsKind::Linux);
        v.system.firmware = Firmware::Bios;
        let args = build_args(&v, &ctx(Accel::Kvm)).unwrap();
        assert_eq!(value(&args, "-cpu"), "host");
        assert!(!args.iter().any(|a| a.contains("pflash")));
    }

    #[test]
    fn explicit_cpu_model_is_kept() {
        let mut v = vm(Arch::X86_64, OsKind::Linux);
        v.system.cpu_model = "Skylake-Client".into();
        let args = build_args(&v, &ctx(Accel::Tcg)).unwrap();
        assert_eq!(value(&args, "-cpu"), "Skylake-Client");
    }

    #[test]
    fn missing_uefi_code_is_not_found() {
        let v = vm(Arch::X86_64, OsKind::Linux);
        let empty = FirmwareInfo {
            share_dir: None,
            files: vec![],
        };
        let mut c = ctx(Accel::Tcg);
        c.firmware = &empty;
        assert!(matches!(build_args(&v, &c), Err(Error::NotFound(_))));
    }

    #[test]
    fn aarch64_on_hvf() {
        let v = vm(Arch::Aarch64, OsKind::Linux);
        let args = build_args(&v, &ctx(Accel::Hvf)).unwrap();
        assert_eq!(value(&args, "-machine"), "virt,highmem=on");
        assert_eq!(value(&args, "-cpu"), "host");
        assert_eq!(value(&args, "-accel"), "hvf");
        assert_eq!(
            all(&args, "-drive")[..2],
            [
                "if=pflash,unit=0,format=raw,readonly=on,file=/qemu/share/edk2-aarch64-code.fd",
                "if=pflash,unit=1,format=qcow2,file=efi/vars.qcow2",
            ]
        );
        let devices = all(&args, "-device");
        assert_eq!(
            devices[..3],
            [
                "qemu-xhci,id=usb",
                "usb-kbd,bus=usb.0",
                "usb-tablet,bus=usb.0"
            ]
        );
    }

    #[test]
    fn aarch64_under_tcg_uses_max() {
        let v = vm(Arch::Aarch64, OsKind::Windows);
        let args = build_args(&v, &ctx(Accel::Tcg)).unwrap();
        assert_eq!(value(&args, "-cpu"), "max");
    }

    #[test]
    fn aarch64_bios_is_rejected() {
        let mut v = vm(Arch::Aarch64, OsKind::Linux);
        v.system.firmware = Firmware::Bios;
        assert!(matches!(
            build_args(&v, &ctx(Accel::Hvf)),
            Err(Error::InvalidConfig(_))
        ));
    }

    #[test]
    fn firmware_path_commas_are_escaped() {
        use crate::host::firmware::FirmwareFile;
        let fw = FirmwareInfo {
            share_dir: None,
            files: vec![FirmwareFile {
                arch: Arch::Aarch64,
                role: FirmwareRole::Code,
                file_name: "edk2-aarch64-code.fd".into(),
                path: Some("/odd,dir/edk2-aarch64-code.fd".into()),
            }],
        };
        let mut c = ctx(Accel::Hvf);
        c.firmware = &fw;
        let args = build_args(&vm(Arch::Aarch64, OsKind::Linux), &c).unwrap();
        assert!(all(&args, "-drive")[0].ends_with("file=/odd,,dir/edk2-aarch64-code.fd"));
    }
}
