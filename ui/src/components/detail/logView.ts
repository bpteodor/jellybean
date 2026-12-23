// The Logs tab: how a QEMU log line is classified and shown.

export type LineLevel = 'meta' | 'error' | 'warning' | 'plain'

export interface LogLine {
  n: number
  text: string
  level: LineLevel
}

/** At most this many lines are shown (the end of the log). */
export const MAX_LINES = 5000

const WARNING = /\bwarning\b|\bdeprecated\b/i
const ERROR =
  /\berror\b|\bfatal\b|\bfailed\b|\bcould not\b|\bcannot\b|\bterminating on signal\b|\bunable to\b|\bnot supported\b/i

/** Lines Jellybean wrote (`# …`), QEMU warnings, errors, or anything else. */
export function classifyLine(line: string): LineLevel {
  if (line.startsWith('# ')) return 'meta'
  // "qemu-system-x86_64: warning: …" is a warning even when it mentions an error.
  if (WARNING.test(line)) return 'warning'
  if (ERROR.test(line)) return 'error'
  return 'plain'
}

/** The log as numbered, classified lines; `problemsOnly` keeps warnings and errors. */
export function logLines(text: string, problemsOnly = false): LogLine[] {
  const all = text.replace(/\n$/, '').split('\n')
  const lines = all.map((t, i) => ({ n: i + 1, text: t, level: classifyLine(t) }))
  const shown = problemsOnly
    ? lines.filter((l) => l.level === 'error' || l.level === 'warning')
    : lines
  return shown.slice(-MAX_LINES)
}

/** "23 Dec 2026, 17:44 (newest)" for a log started at `iso`. */
export function logLabel(iso: string | null, name: string, newest: boolean): string {
  const date = iso ? new Date(iso) : null
  const when =
    date && !Number.isNaN(date.getTime())
      ? date.toLocaleString(undefined, {
          day: 'numeric',
          month: 'short',
          year: 'numeric',
          hour: '2-digit',
          minute: '2-digit',
        })
      : name
  return newest ? `${when} (newest)` : when
}
