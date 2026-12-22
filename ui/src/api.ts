// Typed access to the Rust backend.
//
// Command functions come from the generated `bindings.ts` (tauri-specta). Wrap every call in
// `call()` so a failure always surfaces as an `ApiError` with the backend's typed `kind`.
import type { AppError, ErrorKind } from './bindings'

export type { AppError, ErrorKind }

/** An error from a backend command (or from the IPC layer itself, with kind `Unknown`). */
export class ApiError extends Error {
  readonly kind: ErrorKind | 'Unknown'

  constructor(kind: ErrorKind | 'Unknown', message: string) {
    super(message)
    this.name = 'ApiError'
    this.kind = kind
  }
}

const KINDS: readonly ErrorKind[] = ['NotFound', 'InvalidConfig', 'Qemu', 'Io', 'Busy']

/** True if `value` has the `{ kind, message }` shape the backend sends. */
export function isAppError(value: unknown): value is AppError {
  if (typeof value !== 'object' || value === null) return false
  const v = value as Record<string, unknown>
  return (
    typeof v.message === 'string' &&
    typeof v.kind === 'string' &&
    (KINDS as readonly string[]).includes(v.kind)
  )
}

/** Normalises anything a rejected command can throw into an `ApiError`. */
export function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error
  if (isAppError(error)) return new ApiError(error.kind, error.message)
  if (error instanceof Error) return new ApiError('Unknown', error.message)
  return new ApiError('Unknown', String(error))
}

/**
 * Calls a generated command with type-checked arguments and result.
 * Example: `const v = await call(commands.appVersion)`.
 */
export async function call<A extends unknown[], R>(
  command: (...args: A) => Promise<R>,
  ...args: A
): Promise<R> {
  try {
    return await command(...args)
  } catch (error) {
    throw toApiError(error)
  }
}
