import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AppError } from './bindings/AppError';
import type { BackendEvent } from './bindings/BackendEvent';
import type { Bootstrap } from './bindings/Bootstrap';
import type { CoverImageDto } from './bindings/CoverImageDto';
import type { CoverRefDto } from './bindings/CoverRefDto';
import type { DownloadFileInput } from './bindings/DownloadFileInput';
import type { GenreDto } from './bindings/GenreDto';
import type { ReleaseDto } from './bindings/ReleaseDto';
import type { ScanReportDto } from './bindings/ScanReportDto';
import type { SearchFiltersDto } from './bindings/SearchFiltersDto';
import type { SearchTabDto } from './bindings/SearchTabDto';
import type { SettingsInput } from './bindings/SettingsInput';
import type { ShareFileDto } from './bindings/ShareFileDto';
import type { TransferDto } from './bindings/TransferDto';

export type { AppError } from './bindings/AppError';
export type { BackendEvent } from './bindings/BackendEvent';
export type { Bootstrap } from './bindings/Bootstrap';
export type { CoverImageDto, CoverRefDto, GenreDto, ReleaseDto };
export type { DownloadFileInput } from './bindings/DownloadFileInput';
export type { FileDto } from './bindings/FileDto';
export type { FolderContentsDto } from './bindings/FolderContentsDto';
export type { FolderDto } from './bindings/FolderDto';
export type { ScanReportDto } from './bindings/ScanReportDto';
export type { SearchDeltaDto } from './bindings/SearchDeltaDto';
export type { SearchFiltersDto } from './bindings/SearchFiltersDto';
export type { SearchResultDto } from './bindings/SearchResultDto';
export type { SearchTabDto } from './bindings/SearchTabDto';
export type { SettingsInput } from './bindings/SettingsInput';
export type { SettingsView } from './bindings/SettingsView';
export type { ShareFileDto } from './bindings/ShareFileDto';
export type { TransferDto } from './bindings/TransferDto';
export type { BrowseSharesDto } from './bindings/BrowseSharesDto';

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

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw new Error(translateError(error));
  }
}

export function ping(): Promise<string> {
  return call<string>('ping');
}

export function bootstrap(): Promise<Bootstrap> {
  return call<Bootstrap>('bootstrap');
}

export function saveSettings(input: SettingsInput): Promise<Bootstrap> {
  return call<Bootstrap>('save_settings', { input });
}

export function unlockAccount(password: string): Promise<boolean> {
  return call<boolean>('unlock_account', { password });
}

export function connect(): Promise<void> {
  return call<void>('connect');
}

export function disconnect(): Promise<void> {
  return call<void>('disconnect');
}

export function startSearch(filters: SearchFiltersDto): Promise<SearchTabDto> {
  return call<SearchTabDto>('start_search', { filters });
}

export function stopSearch(id: number): Promise<boolean> {
  return call<boolean>('stop_search', { id });
}

export function listSearches(): Promise<SearchTabDto[]> {
  return call<SearchTabDto[]>('list_searches');
}

export function enqueueDownload(username: string, path: string, size: number): Promise<TransferDto> {
  return call<TransferDto>('enqueue_download', { username, path, size });
}

export function downloadFolder(username: string, files: DownloadFileInput[]): Promise<TransferDto[]> {
  return call<TransferDto[]>('download_folder', { username, files });
}

export function listTransfers(): Promise<TransferDto[]> {
  return call<TransferDto[]>('list_transfers');
}

export function pauseTransfer(id: number): Promise<TransferDto | null> {
  return call<TransferDto | null>('pause_transfer', { id });
}

export function resumeTransfer(id: number): Promise<TransferDto | null> {
  return call<TransferDto | null>('resume_transfer', { id });
}

export function retryTransfer(id: number): Promise<TransferDto | null> {
  return call<TransferDto | null>('retry_transfer', { id });
}

export function cancelTransfer(id: number): Promise<TransferDto | null> {
  return call<TransferDto | null>('cancel_transfer', { id });
}

export function browseUser(username: string): Promise<void> {
  return call<void>('browse_user', { username });
}

export function browseFolder(username: string, folder: string): Promise<number> {
  return call<number>('browse_folder', { username, folder });
}

export function scanShares(): Promise<ScanReportDto> {
  return call<ScanReportDto>('scan_shares');
}

export function listSharedFiles(): Promise<ShareFileDto[]> {
  return call<ShareFileDto[]>('list_shared_files');
}

export function getNews(): Promise<ReleaseDto[]> {
  return call<ReleaseDto[]>('get_news');
}

export function fetchCoverImage(provider: string, releaseId: string): Promise<CoverImageDto> {
  return call<CoverImageDto>('fetch_cover_image', { provider, releaseId });
}

export function resolveGenre(filename: string): Promise<string> {
  return call<string>('resolve_genre', { filename });
}

export function openExternal(url: string): Promise<void> {
  return call<void>('open_external', { url });
}

export function onBackendEvents(handler: (events: BackendEvent[]) => void): Promise<UnlistenFn> {
  return listen<BackendEvent[]>('crateseek://events', (event) => {
    handler(event.payload);
  });
}
