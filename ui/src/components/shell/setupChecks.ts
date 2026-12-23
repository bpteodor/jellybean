// First-run setup: what Jellybean needs from the host, and how to install what is missing.
import type { HostInfo_Serialize } from '../../bindings'

export type SetupStatus = 'ok' | 'missing' | 'old'

export interface SetupItem {
  id: 'qemu' | 'firmware' | 'swtpm'
  title: string
  status: SetupStatus
  /** VMs can't run without it. */
  required: boolean
  /** What was found, or what is missing and why it matters. */
  detail: string
  /** Shell command that fixes it (copyable), when there is one. */
  command: string | null
}

function versionLabel(v: { major: number; minor: number; patch: number } | null): string {
  return v ? `${v.major}.${v.minor}.${v.patch}` : ''
}

/** The checklist for `host`. Commands are Homebrew ones on macOS. */
export function setupItems(host: HostInfo_Serialize): SetupItem[] {
  const mac = host.os === 'macos'
  const min = `${host.min_version.major}.${host.min_version.minor}`
  const qemu: SetupItem = !host.qemu_found
    ? {
        id: 'qemu',
        title: 'QEMU',
        status: 'missing',
        required: true,
        detail: `Runs the virtual machines. Jellybean needs QEMU ${min} or later.`,
        command: host.install_hint ?? (mac ? 'brew install qemu' : null),
      }
    : !host.version_supported
      ? {
          id: 'qemu',
          title: 'QEMU',
          status: 'old',
          required: true,
          detail: `Version ${versionLabel(host.version) || 'unknown'} is too old; Jellybean needs ${min} or later.`,
          command: host.install_hint ?? (mac ? 'brew upgrade qemu' : null),
        }
      : {
          id: 'qemu',
          title: 'QEMU',
          status: 'ok',
          required: true,
          detail: `Version ${versionLabel(host.version)}`,
          command: null,
        }

  const missingFirmware = host.firmware.files.filter((f) => !f.path && !f.optional)
  const firmware: SetupItem =
    missingFirmware.length === 0
      ? {
          id: 'firmware',
          title: 'UEFI firmware',
          status: 'ok',
          required: true,
          detail: host.firmware.share_dir ? `In ${host.firmware.share_dir}` : 'Found',
          command: null,
        }
      : {
          id: 'firmware',
          title: 'UEFI firmware',
          status: 'missing',
          required: true,
          detail: `Missing ${missingFirmware.map((f) => f.file_name).join(', ')}. ARM VMs and UEFI x86 VMs start from it; it comes with QEMU.`,
          command: host.qemu_found ? (mac ? 'brew reinstall qemu' : null) : null,
        }

  const swtpm: SetupItem = host.swtpm
    ? {
        id: 'swtpm',
        title: 'swtpm (optional)',
        status: 'ok',
        required: false,
        detail: host.swtpm,
        command: null,
      }
    : {
        id: 'swtpm',
        title: 'swtpm (optional)',
        status: 'missing',
        required: false,
        detail: 'A software TPM. Only Windows 11 needs it.',
        command: mac ? 'brew install swtpm' : null,
      }

  return [qemu, firmware, swtpm]
}

/** Something required is missing or too old: VMs can't run yet. */
export function setupBlocked(items: SetupItem[]): boolean {
  return items.some((i) => i.required && i.status !== 'ok')
}
