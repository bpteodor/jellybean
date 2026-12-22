import { defineStore } from 'pinia'

export type ToastKind = 'info' | 'success' | 'warning' | 'error'

export interface Toast {
  id: number
  kind: ToastKind
  title: string
  message: string
  /** Small label before the message, e.g. the error kind. */
  tag: string
}

export interface ToastInput {
  kind?: ToastKind
  title: string
  message?: string
  tag?: string
  /** Milliseconds until it closes by itself; 0 keeps it until dismissed. Errors default to 0. */
  timeout?: number
}

const DEFAULT_TIMEOUT = 4000
const MAX_TOASTS = 5

const timers = new Map<number, ReturnType<typeof setTimeout>>()
let nextId = 0

/** Transient notifications shown by `MToastStack` in the window corner. */
export const useToastsStore = defineStore('toasts', {
  state: () => ({
    items: [] as Toast[],
  }),
  actions: {
    /** Shows a toast and returns its id. The oldest is dropped beyond five. */
    push(input: ToastInput): number {
      nextId += 1
      const id = nextId
      const kind = input.kind ?? 'info'
      this.items.push({
        id,
        kind,
        title: input.title,
        message: input.message ?? '',
        tag: input.tag ?? '',
      })
      while (this.items.length > MAX_TOASTS) this.dismiss(this.items[0]!.id)
      const timeout = input.timeout ?? (kind === 'error' ? 0 : DEFAULT_TIMEOUT)
      if (timeout > 0)
        timers.set(
          id,
          setTimeout(() => this.dismiss(id), timeout),
        )
      return id
    },
    dismiss(id: number) {
      clearTimeout(timers.get(id))
      timers.delete(id)
      this.items = this.items.filter((t) => t.id !== id)
    },
    clear() {
      for (const t of [...this.items]) this.dismiss(t.id)
    },
  },
})
