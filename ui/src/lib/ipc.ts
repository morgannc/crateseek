import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { AnalysisStatusDto } from './bindings/AnalysisStatusDto';
import type { BackendEvent } from './bindings/BackendEvent';
import type { Bootstrap } from './bindings/Bootstrap';
import type { CoverImageDto } from './bindings/CoverImageDto';
import type { CoverRefDto } from './bindings/CoverRefDto';
import type { DownloadFileInput } from './bindings/DownloadFileInput';
import type { FollowDto } from './bindings/FollowDto';
import type { FollowProviderDto } from './bindings/FollowProviderDto';
import type { FollowReleaseDto } from './bindings/FollowReleaseDto';
import type { GenreDto } from './bindings/GenreDto';
import type { NewReleaseEventDto } from './bindings/NewReleaseEventDto';
import type { NewWishlistItemInput } from './bindings/NewWishlistItemInput';
import type { PlayerStateDto } from './bindings/PlayerStateDto';
import type { PlaylistDto } from './bindings/PlaylistDto';
import type { PlaylistItemDto } from './bindings/PlaylistItemDto';
import type { PlaylistItemInput } from './bindings/PlaylistItemInput';
import type { ReleaseDto } from './bindings/ReleaseDto';
import type { ScanReportDto } from './bindings/ScanReportDto';
import type { SearchFiltersDto } from './bindings/SearchFiltersDto';
import type { SearchTabDto } from './bindings/SearchTabDto';
import type { SettingsInput } from './bindings/SettingsInput';
import type { ShareFileDto } from './bindings/ShareFileDto';
import type { SharedTrackAnalysisDto } from './bindings/SharedTrackAnalysisDto';
import type { TransferDto } from './bindings/TransferDto';
import type { WishlistItemDto } from './bindings/WishlistItemDto';

export { isAppError, translateError } from './errors';

export type { AnalysisStatusDto } from './bindings/AnalysisStatusDto';
export type { AppError } from './bindings/AppError';
export type { BackendEvent } from './bindings/BackendEvent';
export type { Bootstrap } from './bindings/Bootstrap';
export type { CoverImageDto, CoverRefDto, GenreDto, ReleaseDto };
export type { DownloadFileInput } from './bindings/DownloadFileInput';
export type { FileDto } from './bindings/FileDto';
export type { FolderContentsDto } from './bindings/FolderContentsDto';
export type { FolderDto } from './bindings/FolderDto';
export type { FollowDto } from './bindings/FollowDto';
export type { FollowProviderDto } from './bindings/FollowProviderDto';
export type { FollowReleaseDto } from './bindings/FollowReleaseDto';
export type { NewReleaseEventDto } from './bindings/NewReleaseEventDto';
export type { NewWishlistItemInput } from './bindings/NewWishlistItemInput';
export type { PlayerStateDto } from './bindings/PlayerStateDto';
export type { TrackInfoDto } from './bindings/TrackInfoDto';
export type { PlaylistDto } from './bindings/PlaylistDto';
export type { PlaylistItemDto } from './bindings/PlaylistItemDto';
export type { PlaylistItemInput } from './bindings/PlaylistItemInput';
export type { ScanReportDto } from './bindings/ScanReportDto';
export type { SearchDeltaDto } from './bindings/SearchDeltaDto';
export type { SearchFiltersDto } from './bindings/SearchFiltersDto';
export type { SearchResultDto } from './bindings/SearchResultDto';
export type { SearchTabDto } from './bindings/SearchTabDto';
export type { SettingsInput } from './bindings/SettingsInput';
export type { SettingsView } from './bindings/SettingsView';
export type { QualityScoreDto } from './bindings/QualityScoreDto';
export type { ShareFileDto } from './bindings/ShareFileDto';
export type { SharedTrackAnalysisDto } from './bindings/SharedTrackAnalysisDto';
export type { TrackAnalysisDto } from './bindings/TrackAnalysisDto';
export type { TransferDto } from './bindings/TransferDto';
export type { BrowseSharesDto } from './bindings/BrowseSharesDto';
export type { WishlistItemDto } from './bindings/WishlistItemDto';

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(command, args);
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

export function exportLogs(): Promise<string> {
  return call<string>('export_logs');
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

export function openTransferFile(id: number): Promise<void> {
  return call<void>('open_transfer_file', { id });
}

export function revealTransferFile(id: number): Promise<void> {
  return call<void>('reveal_transfer_file', { id });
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

export function resolveReleasePreview(
  provider: string,
  releaseId: string,
): Promise<string | null> {
  return call<string | null>('resolve_release_preview', { provider, releaseId });
}

export function resolveGenre(filename: string): Promise<string> {
  return call<string>('resolve_genre', { filename });
}

export function openExternal(url: string): Promise<void> {
  return call<void>('open_external', { url });
}

export function listPlaylists(): Promise<PlaylistDto[]> {
  return call<PlaylistDto[]>('list_playlists');
}

export function createPlaylist(name: string): Promise<PlaylistDto> {
  return call<PlaylistDto>('create_playlist', { name });
}

export function renamePlaylist(id: number, name: string): Promise<PlaylistDto> {
  return call<PlaylistDto>('rename_playlist', { id, name });
}

export function deletePlaylist(id: number): Promise<boolean> {
  return call<boolean>('delete_playlist', { id });
}

export function getPlaylist(id: number): Promise<PlaylistDto> {
  return call<PlaylistDto>('get_playlist', { id });
}

export function addPlaylistItem(id: number, input: PlaylistItemInput): Promise<PlaylistItemDto> {
  return call<PlaylistItemDto>('add_playlist_item', { id, input });
}

export function addPlaylistLocalFile(
  id: number,
  path: string,
  title?: string,
  artist?: string,
): Promise<PlaylistItemDto> {
  return call<PlaylistItemDto>('add_playlist_local_file', {
    id,
    path,
    title: title ?? null,
    artist: artist ?? null,
  });
}

export function removePlaylistItem(playlistId: number, itemId: number): Promise<boolean> {
  return call<boolean>('remove_playlist_item', { playlistId, itemId });
}

export function reorderPlaylistItems(playlistId: number, itemIds: number[]): Promise<PlaylistDto> {
  return call<PlaylistDto>('reorder_playlist_items', { playlistId, itemIds });
}

export function exportPlaylistM3u8(playlistId: number, destinationDir?: string): Promise<string> {
  return call<string>('export_playlist_m3u8', {
    playlistId,
    destinationDir: destinationDir ?? null,
  });
}

export function listWishlist(): Promise<WishlistItemDto[]> {
  return call<WishlistItemDto[]>('list_wishlist');
}

export function addWishlistItem(input: NewWishlistItemInput): Promise<WishlistItemDto> {
  return call<WishlistItemDto>('add_wishlist_item', { input });
}

export function addWishlistFromSearch(path: string): Promise<WishlistItemDto> {
  return call<WishlistItemDto>('add_wishlist_from_search', { path });
}

export function deleteWishlistItem(id: number): Promise<boolean> {
  return call<boolean>('delete_wishlist_item', { id });
}

export function listFollows(): Promise<FollowDto[]> {
  return call<FollowDto[]>('list_follows');
}

export function addFollow(
  kind: string,
  provider: string,
  providerId: string,
  name: string,
): Promise<FollowDto> {
  return call<FollowDto>('add_follow', { kind, provider, providerId, name });
}

export function removeFollow(id: number): Promise<boolean> {
  return call<boolean>('remove_follow', { id });
}

export function listFollowReleases(followId: number): Promise<FollowReleaseDto[]> {
  return call<FollowReleaseDto[]>('list_follow_releases', { followId });
}

export function markFollowSeen(followId: number): Promise<number> {
  return call<number>('mark_follow_seen', { followId });
}

export function markAllFollowsSeen(): Promise<number> {
  return call<number>('mark_all_follows_seen');
}

export function followProviders(): Promise<FollowProviderDto[]> {
  return call<FollowProviderDto[]>('follow_providers');
}

export function checkFollows(): Promise<NewReleaseEventDto[]> {
  return call<NewReleaseEventDto[]>('check_follows');
}

export function playerPlayPlaylist(playlistId: number): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_play_playlist', { playlistId });
}

export function playerPlayTransfer(id: number): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_play_transfer', { id });
}

export function playerPlayLocal(
  path: string,
  title?: string,
  artist?: string,
): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_play_local', {
    path,
    title: title ?? null,
    artist: artist ?? null,
  });
}

export function playerState(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_state');
}

export function playerPlayPreview(
  provider: string,
  url: string,
  title: string,
  artist: string,
): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_play_preview', { provider, url, title, artist });
}

export function playerPause(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_pause');
}

export function playerResume(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_resume');
}

export function playerToggle(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_toggle');
}

export function playerNext(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_next');
}

export function playerPrevious(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_previous');
}

export function playerStop(): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_stop');
}

export function playerSeek(positionMs: number): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_seek', { positionMs });
}

export function playerSetVolume(volume: number): Promise<PlayerStateDto> {
  return call<PlayerStateDto>('player_set_volume', { volume });
}

export function onBackendEvents(handler: (events: BackendEvent[]) => void): Promise<UnlistenFn> {
  return listen<BackendEvent[]>('crateseek://events', (event) => {
    handler(event.payload);
  });
}

export function listSharedAnalysis(): Promise<SharedTrackAnalysisDto[]> {
  return call<SharedTrackAnalysisDto[]>('list_shared_analysis');
}

export function setTrackAnalysis(
  path: string,
  bpm: number | null,
  key: string | null,
): Promise<SharedTrackAnalysisDto> {
  return call<SharedTrackAnalysisDto>('set_track_analysis', { path, bpm, key });
}

export function analysisStatus(): Promise<AnalysisStatusDto> {
  return call<AnalysisStatusDto>('analysis_status');
}

export function startAnalysis(): Promise<void> {
  return call<void>('start_analysis');
}

export function cancelAnalysis(): Promise<void> {
  return call<void>('cancel_analysis');
}
