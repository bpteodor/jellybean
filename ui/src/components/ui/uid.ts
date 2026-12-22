let next = 0

/** A page-unique id for wiring labels to inputs. */
export function uid(prefix = 'm'): string {
  next += 1
  return `${prefix}-${next}`
}
