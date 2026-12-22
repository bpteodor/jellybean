// The one place where a failed backend call becomes something the user sees.
import { toApiError, type ApiError, type ErrorKind } from './api'
import { useToastsStore, type ToastKind } from './stores/toasts'

/** Short, human name for each backend error kind (shown on the toast). */
export const KIND_LABEL: Record<ErrorKind | 'Unknown', string> = {
  NotFound: 'Not found',
  InvalidConfig: 'Invalid settings',
  Qemu: 'QEMU error',
  Io: 'File error',
  Busy: 'Busy',
  Unknown: 'Unexpected error',
}

/** Busy means "not now" rather than "broken": it gets a warning toast. */
function toastKind(kind: ErrorKind | 'Unknown'): ToastKind {
  return kind === 'Busy' ? 'warning' : 'error'
}

/** Shows `error` as a toast titled `title`, labelled with its kind. Returns the typed error. */
export function showError(title: string, error: unknown): ApiError {
  const e = toApiError(error)
  useToastsStore().push({
    kind: toastKind(e.kind),
    title,
    message: e.message,
    tag: KIND_LABEL[e.kind],
  })
  return e
}

/**
 * Runs a user-triggered action (usually a store action that calls the backend). On failure it
 * shows a toast via `showError` and resolves to `undefined` instead of throwing.
 */
export async function attempt<R>(title: string, action: () => Promise<R>): Promise<R | undefined> {
  try {
    return await action()
  } catch (error) {
    showError(title, error)
    return undefined
  }
}
