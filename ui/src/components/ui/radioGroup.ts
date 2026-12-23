/**
 * Keyboard use of a radio group (WAI-ARIA): the arrow keys move to the previous or next
 * enabled radio and choose it; Home and End go to the first and last. Put it on the element
 * with `role="radiogroup"` as its `keydown` handler.
 */
export function onRadioGroupKeydown(event: KeyboardEvent): void {
  const group = event.currentTarget as HTMLElement | null
  if (!group) return
  const radios = [...group.querySelectorAll<HTMLElement>('[role="radio"]')].filter(
    (r) => !(r as HTMLButtonElement).disabled,
  )
  const at = radios.indexOf(document.activeElement as HTMLElement)
  if (at < 0 || !radios.length) return
  const n = radios.length
  let next: number
  switch (event.key) {
    case 'ArrowDown':
    case 'ArrowRight':
      next = (at + 1) % n
      break
    case 'ArrowUp':
    case 'ArrowLeft':
      next = (at - 1 + n) % n
      break
    case 'Home':
      next = 0
      break
    case 'End':
      next = n - 1
      break
    default:
      return
  }
  event.preventDefault()
  radios[next]!.focus()
  radios[next]!.click()
}
