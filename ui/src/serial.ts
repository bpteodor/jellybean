// Turning raw serial-console bytes into text for a plain <pre>.

/** ANSI/VT escape sequences: CSI (`ESC [ … letter`), OSC (`ESC ] … BEL`), and 2-byte escapes. */
const ESCAPES = /\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_]/g

/** Removes escape sequences, carriage returns and other control characters but tab and newline. */
export function cleanSerial(text: string): string {
  return text.replace(ESCAPES, '').replace(/[\x00-\x08\x0b-\x1f\x7f]/g, '')
}

/** Most characters kept in a serial panel; older output is dropped. */
export const MAX_SERIAL_CHARS = 200_000

/** Appends `chunk` to `text`, keeping at most `max` characters (from the end). */
export function appendCapped(text: string, chunk: string, max = MAX_SERIAL_CHARS): string {
  const all = text + chunk
  return all.length > max ? all.slice(all.length - max) : all
}
