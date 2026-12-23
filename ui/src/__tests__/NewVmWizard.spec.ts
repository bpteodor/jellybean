import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import NewVmWizard, { type WizardStep } from '../components/wizard/NewVmWizard.vue'

const q = (sel: string) => document.querySelector(sel) as HTMLButtonElement | null

function steps(valid: boolean[]): WizardStep[] {
  return ['mode', 'os', 'summary'].map((id, i) => ({ id, label: id, valid: valid[i]! }))
}

async function mountWizard(props: Record<string, unknown>) {
  const w = mount(NewVmWizard, {
    props: { open: true, modelValue: 'mode', steps: steps([true, false, false]), ...props },
    slots: { mode: '<p class="pane-mode">mode</p>', os: '<p class="pane-os">os</p>' },
    attachTo: document.body,
  })
  await flushPromises()
  return w
}

describe('NewVmWizard', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('shows the current step and moves with Next / Back only when valid', async () => {
    const w = await mountWizard({})
    expect(q('.pane-mode')).not.toBeNull()
    expect(q('[data-test="wizard-back"]')).toBeNull()
    expect(q('[data-test="wizard-step-mode"]')!.getAttribute('aria-current')).toBe('step')
    // Step 3 can't be reached while step 2 is invalid.
    expect(q('[data-test="wizard-step-summary"]')!.disabled).toBe(true)
    q('[data-test="wizard-next"]')!.click()
    expect(w.emitted('update:modelValue')).toEqual([['os']])

    await w.setProps({ modelValue: 'os' })
    expect(q('.pane-os')).not.toBeNull()
    expect(q('[data-test="wizard-next"]')!.disabled).toBe(true)
    q('[data-test="wizard-back"]')!.click()
    expect(w.emitted('update:modelValue')!.at(-1)).toEqual(['mode'])
  })

  it('offers Create on the last step once every step is valid', async () => {
    const w = await mountWizard({ modelValue: 'summary', steps: steps([true, true, false]) })
    expect(q('[data-test="wizard-next"]')).toBeNull()
    expect(q('[data-test="wizard-create"]')!.disabled).toBe(true)
    await w.setProps({ steps: steps([true, true, true]) })
    q('[data-test="wizard-create"]')!.click()
    expect(w.emitted('create')).toHaveLength(1)
  })

  it('closes at once when nothing was chosen, and asks first otherwise', async () => {
    const clean = await mountWizard({})
    q('[data-test="wizard-cancel"]')!.click()
    expect(clean.emitted('update:open')).toEqual([[false]])
    clean.unmount()

    const dirty = await mountWizard({ dirty: true })
    document
      .querySelector('[role="dialog"]')!
      .dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await flushPromises()
    expect(dirty.emitted('update:open')).toBeUndefined()
    expect(document.body.textContent).toContain('Discard this VM?')
    const discard = [...document.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Discard',
    )!
    discard.click()
    expect(dirty.emitted('update:open')).toEqual([[false]])
  })

  it('locks navigation while creating', async () => {
    const w = await mountWizard({ busy: true, modelValue: 'os', steps: steps([true, true, true]) })
    expect(q('[data-test="wizard-back"]')!.disabled).toBe(true)
    expect(q('[data-test="wizard-step-mode"]')!.disabled).toBe(true)
    q('[data-test="wizard-cancel"]')!.click()
    expect(w.emitted('update:open')).toBeUndefined()
  })
})
