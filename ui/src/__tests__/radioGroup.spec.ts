import { describe, expect, it, vi } from 'vitest'
import { onRadioGroupKeydown } from '../components/ui/radioGroup'

function group() {
  const el = document.createElement('div')
  el.setAttribute('role', 'radiogroup')
  el.innerHTML = `
    <button role="radio" data-i="0"></button>
    <button role="radio" data-i="1" disabled></button>
    <button role="radio" data-i="2"></button>
    <button role="radio" data-i="3"></button>`
  document.body.appendChild(el)
  el.addEventListener('keydown', onRadioGroupKeydown)
  const radios = [...el.querySelectorAll('button')] as HTMLButtonElement[]
  const clicked = vi.fn()
  radios.forEach((r) => r.addEventListener('click', () => clicked(r.dataset.i)))
  return { el, radios, clicked }
}

const key = (target: HTMLElement, k: string) => {
  const e = new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true })
  target.dispatchEvent(e)
  return e
}

describe('onRadioGroupKeydown', () => {
  it('moves and chooses with the arrow keys, skipping disabled radios, and wraps', () => {
    const { el, radios, clicked } = group()
    radios[0]!.focus()
    expect(key(radios[0]!, 'ArrowDown').defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(radios[2])
    expect(clicked).toHaveBeenLastCalledWith('2')
    key(radios[2]!, 'ArrowRight')
    key(radios[3]!, 'ArrowDown')
    expect(document.activeElement).toBe(radios[0])
    key(radios[0]!, 'ArrowUp')
    expect(document.activeElement).toBe(radios[3])
    key(radios[3]!, 'Home')
    expect(document.activeElement).toBe(radios[0])
    key(radios[0]!, 'End')
    expect(clicked).toHaveBeenLastCalledWith('3')
    // Other keys are left alone.
    expect(key(radios[3]!, 'a').defaultPrevented).toBe(false)
    el.remove()
  })
})
