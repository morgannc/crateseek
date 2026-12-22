import type {
  CoverRefDto,
  FollowProviderDto,
  ShareFileDto,
  TrackInfoDto,
  TransferDto,
} from './ipc';
import type { TranslationKey } from './i18n.messages';
import { formatDateTime, formatDuration } from './format';

export type FollowKind = 'artist' | 'label';
export type MoveDirection = 'up' | 'down';

export interface LocalCandidate {
  path: string;
  title: string | null;
  artist: string | null;
  label: string;
}

type SharedFileCandidateSource = Pick<ShareFileDto, 'path' | 'title' | 'artist'> & {
  local_path?: string | null;
};

export function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

export function moveItemIds(
  items: readonly { id: number }[],
  index: number,
  direction: MoveDirection,
): number[] {
  const ids = items.map((item) => item.id);
  const target = direction === 'up' ? index - 1 : index + 1;
  if (index < 0 || index >= ids.length || target < 0 || target >= ids.length) return ids;
  const [moved] = ids.splice(index, 1);
  if (moved === undefined) return ids;
  ids.splice(target, 0, moved);
  return ids;
}

export function canMoveItem(index: number, count: number, direction: MoveDirection): boolean {
  return direction === 'up' ? index > 0 : index >= 0 && index < count - 1;
}

export function wishlistSearchQuery(artist: string, title: string): string {
  return [artist.trim(), title.trim()].filter(Boolean).join(' ');
}

export function optionalText(value: string): string | null {
  const trimmed = value.trim();
  return trimmed ? trimmed : null;
}

export function providerSupportsKind(provider: FollowProviderDto, kind: FollowKind): boolean {
  return kind === 'label' ? provider.supports_label : provider.supports_artist;
}

export function providersForKind(
  providers: readonly FollowProviderDto[],
  kind: FollowKind,
): FollowProviderDto[] {
  return providers.filter((provider) => providerSupportsKind(provider, kind));
}

export function providerLabelKey(provider: string): TranslationKey | null {
  switch (provider) {
    case 'musicbrainz':
      return 'newsSourceMusicBrainz';
    case 'deezer':
      return 'newsSourceDeezer';
    case 'itunes':
      return 'newsSourceItunes';
    case 'feeds':
      return 'newsSourceFeeds';
    default:
      return null;
  }
}

export function sharedFileCandidates(files: readonly SharedFileCandidateSource[]): LocalCandidate[] {
  const result: LocalCandidate[] = [];
  const seen = new Set<string>();
  for (const file of files) {
    const localPath = file.local_path?.trim();
    const path = (localPath || file.path).trim();
    if (!path || seen.has(path)) continue;
    seen.add(path);
    const title = file.title?.trim() ?? '';
    const artist = file.artist?.trim() ?? '';
    const label = artist && title ? `${artist} — ${title}` : title || artist || fileName(path);
    result.push({ path, title: title || null, artist: artist || null, label });
  }
  return result;
}

export function completedDownloadCandidates(transfers: readonly TransferDto[]): LocalCandidate[] {
  const result: LocalCandidate[] = [];
  const seen = new Set<string>();
  for (const transfer of transfers) {
    if (transfer.direction !== 'download' || transfer.state !== 'completed') continue;
    const path = transfer.local_path.trim();
    if (!path || seen.has(path)) continue;
    seen.add(path);
    result.push({ path, title: null, artist: null, label: fileName(path) });
  }
  return result;
}

export function coverRef(
  provider: string | null | undefined,
  releaseId: string | null | undefined,
): CoverRefDto | null {
  const cleanProvider = provider?.trim();
  const cleanRelease = releaseId?.trim();
  if (!cleanProvider || !cleanRelease) return null;
  return { provider: cleanProvider, release_id: cleanRelease };
}

export function formatTimestamp(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value <= 0) return '—';
  return formatDateTime(value);
}

export function formatDurationMs(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) return '—';
  return formatDuration(value / 1000);
}

export function formatPlayerTime(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) return '—';
  return formatDuration(value / 1000);
}

export function clampVolume(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.max(0, Math.min(1, value));
}

export function clampSeek(value: number, durationMs: number | null | undefined): number {
  if (!Number.isFinite(value) || value < 0) return 0;
  if (durationMs === null || durationMs === undefined || !Number.isFinite(durationMs) || durationMs <= 0) {
    return Math.round(value);
  }
  return Math.round(Math.min(value, durationMs));
}

export function playerTrackLabel(track: TrackInfoDto | null | undefined): string {
  if (!track) return '';
  const title = track.title.trim();
  const artist = track.artist.trim();
  if (title && artist) return `${title} — ${artist}`;
  return title || artist || track.id;
}

export function hasPreviewUrl(release: { preview_url: string | null }): boolean {
  return Boolean(release.preview_url?.trim());
}

export function canResolvePreviewSource(source: string): boolean {
  const normalized = source.trim().toLowerCase();
  return normalized === 'deezer' || normalized === 'itunes';
}
