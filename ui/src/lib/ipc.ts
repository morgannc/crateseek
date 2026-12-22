import { invoke } from '@tauri-apps/api/core';
import type { AppError } from './bindings/AppError';

export type { AppError } from './bindings/AppError';

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as AppError).code === 'string' &&
    typeof (value as AppError).message === 'string'
  );
}

export function translateError(error: unknown): string {
  if (isAppError(error)) {
    return `${error.code}: ${error.message}`;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return 'unexpected error';
}

export async function ping(): Promise<string> {
  try {
    return await invoke<string>('ping');
  } catch (error) {
    throw new Error(translateError(error));
  }
}
