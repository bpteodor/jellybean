//! The QEMU argument vector for one VM.
//!
//! Paths inside the bundle (`run/qmp.sock`, `disks/…`) are emitted **relative**: QEMU
//! must be started with the bundle folder as its working directory. This keeps the
//! QMP socket path short (unix socket paths are limited to ~104 bytes on macOS) and
//! the command line readable in the "Show QEMU command line" view.

use std::path::Path;

use super::AccelChoice;
use crate::{Result, VmConfig};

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
}

/// Builds the arguments (without the binary) to start `vm`.
pub fn build_args(vm: &VmConfig, ctx: &LaunchContext) -> Result<Vec<String>> {
    let mut a = Args::default();
    common(&mut a, vm);
    a.opt("-accel", ctx.accel.qemu_arg());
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

    pub(crate) fn ctx(accel: Accel) -> LaunchContext<'static> {
        LaunchContext {
            bundle_dir: Path::new("/vms/Test.jellybean"),
            accel: AccelChoice {
                accel,
                native: accel.is_hypervisor(),
                reason: String::new(),
            },
        }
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
}
