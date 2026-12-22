import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import NumberField from '../components/NumberField.vue'

describe('NumberField', () => {
  it('emits update:modelValue with whole numbers only', async () => {
    const wrapper = mount(NumberField, { props: { modelValue: 2, label: 'Cores', testId: 'n' } })
    const input = wrapper.get('[data-test="n"]')
    expect((input.element as HTMLInputElement).value).toBe('2')
    await input.setValue('6')
    await input.setValue('')
    expect(wrapper.emitted('update:modelValue')).toEqual([[6]])
  })
})
