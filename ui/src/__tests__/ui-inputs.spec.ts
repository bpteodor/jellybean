import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import MButton from '../components/ui/MButton.vue'
import MIconButton from '../components/ui/MIconButton.vue'
import MTextInput from '../components/ui/MTextInput.vue'
import MNumberInput from '../components/ui/MNumberInput.vue'
import MSelect from '../components/ui/MSelect.vue'
import MToggle from '../components/ui/MToggle.vue'
import MSlider from '../components/ui/MSlider.vue'

describe('MButton', () => {
  it('renders the variant class and emits click', async () => {
    const w = mount(MButton, { props: { variant: 'primary' }, slots: { default: 'Start' } })
    expect(w.classes()).toContain('m-button--primary')
    expect(w.text()).toBe('Start')
    await w.trigger('click')
    expect(w.emitted('click')).toHaveLength(1)
  })

  it('is disabled while loading and does not emit', async () => {
    const w = mount(MButton, { props: { loading: true }, slots: { default: 'Go' } })
    expect(w.attributes('disabled')).toBeDefined()
    expect(w.attributes('aria-busy')).toBe('true')
    await w.trigger('click')
    expect(w.emitted('click')).toBeUndefined()
  })

  it('defaults to type=button so it never submits forms by accident', () => {
    expect(mount(MButton).attributes('type')).toBe('button')
  })
})

describe('MIconButton', () => {
  it('uses the label for aria-label and title, and aria-pressed when toggle', () => {
    const w = mount(MIconButton, { props: { label: 'Settings', toggle: true, active: true } })
    expect(w.attributes('aria-label')).toBe('Settings')
    expect(w.attributes('title')).toBe('Settings')
    expect(w.attributes('aria-pressed')).toBe('true')
  })
})

describe('MTextInput', () => {
  it('links the label and emits on input', async () => {
    const w = mount(MTextInput, { props: { modelValue: 'a', label: 'Name' } })
    const input = w.get('input')
    expect(w.get('label').attributes('for')).toBe(input.attributes('id'))
    await input.setValue('Alpine')
    expect(w.emitted('update:modelValue')).toEqual([['Alpine']])
  })

  it('shows the error instead of the hint and marks the input invalid', () => {
    const w = mount(MTextInput, {
      props: { modelValue: '', label: 'Name', hint: 'h', error: 'Required' },
    })
    expect(w.get('[role="alert"]').text()).toBe('Required')
    expect(w.find('.m-field__hint').exists()).toBe(false)
    expect(w.get('input').attributes('aria-invalid')).toBe('true')
  })
})

describe('MNumberInput', () => {
  it('emits whole numbers and ignores empty input', async () => {
    const w = mount(MNumberInput, { props: { modelValue: 2, label: 'Cores' } })
    const input = w.get('input')
    await input.setValue('6')
    await input.setValue('')
    expect(w.emitted('update:modelValue')).toEqual([[6]])
  })

  it('clamps to min/max on blur', async () => {
    const w = mount(MNumberInput, { props: { modelValue: 99, label: 'Cores', min: 1, max: 8 } })
    await w.get('input').trigger('blur')
    expect(w.emitted('update:modelValue')).toEqual([[8]])
    expect((w.get('input').element as HTMLInputElement).value).toBe('8')
  })
})

describe('MSelect', () => {
  const options = [
    { value: 1, label: 'One' },
    { value: 2, label: 'Two' },
    { value: 'x', label: 'Ex', disabled: true },
  ]

  it('selects the option matching modelValue and keeps the value type', async () => {
    const w = mount(MSelect, { props: { modelValue: 2, options, label: 'N' } })
    const select = w.get('select').element as HTMLSelectElement
    expect(select.selectedIndex).toBe(1)
    await w.get('select').setValue('0')
    expect(w.emitted('update:modelValue')).toEqual([[1]])
    expect(w.findAll('option')[2]!.attributes('disabled')).toBeDefined()
  })
})

describe('MToggle', () => {
  it('flips the value with switch semantics', async () => {
    const w = mount(MToggle, { props: { modelValue: false, label: 'UEFI' } })
    const sw = w.get('[role="switch"]')
    expect(sw.attributes('aria-checked')).toBe('false')
    await sw.trigger('click')
    await w.get('.m-toggle__label').trigger('click')
    expect(w.emitted('update:modelValue')).toEqual([[true], [true]])
  })

  it('does nothing when disabled', async () => {
    const w = mount(MToggle, { props: { modelValue: false, label: 'x', disabled: true } })
    await w.get('.m-toggle__label').trigger('click')
    expect(w.emitted('update:modelValue')).toBeUndefined()
  })
})

describe('MSlider', () => {
  it('emits numbers and shows the value with its unit', async () => {
    const w = mount(MSlider, {
      props: { modelValue: 4, min: 1, max: 8, label: 'Cores', unit: 'cores' },
    })
    expect(w.get('.m-slider__value').text()).toBe('4 cores')
    await w.get('input').setValue('6')
    expect(w.emitted('update:modelValue')).toEqual([[6]])
  })

  it('computes the fill percentage', () => {
    const w = mount(MSlider, { props: { modelValue: 5, min: 0, max: 10 } })
    expect(w.get('input').attributes('style')).toContain('--fill: 50%')
  })
})
