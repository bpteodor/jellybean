/** Characters that need no quoting in a POSIX shell word. */
const SAFE = /^[A-Za-z0-9_\-+=.,:/@%]+$/

/** Quotes one argument for display in a shell (single quotes; `'` becomes `'\''`). */
export function shellQuote(arg: string): string {
  if (arg !== '' && SAFE.test(arg)) return arg
  return `'${arg.replace(/'/g, `'\\''`)}'`
}

/**
 * A command line for reading and copying: options start new lines (` \` continuations).
 * Jellybean itself never runs commands through a shell — this is for people.
 */
export function formatCommand(binary: string, args: string[]): string {
  let out = shellQuote(binary)
  for (const arg of args) {
    out += arg.startsWith('-') ? ` \\\n  ${shellQuote(arg)}` : ` ${shellQuote(arg)}`
  }
  return out
}
