import type { QualityScoreDto } from './ipc';
import type { TranslationKey } from './i18n.messages';

export type Translate = (key: TranslationKey, vars?: Record<string, string | number>) => string;

export const SCORE_MAX = 100;
export const MIN_BPM = 20;
export const MAX_BPM = 400;
export const MAX_KEY_LENGTH = 64;

export interface ParsedInput<T> {
  value: T;
  valid: boolean;
}

export function scoreTooltip(score: QualityScoreDto, translate: Translate): string {
  const lines = [
    translate('scoreDisclaimer'),
    translate('scoreFormatBitrate', {
      value: score.format_bitrate,
      max: score.max_format_bitrate,
    }),
    translate('scoreConsistency', {
      value: score.consistency,
      max: score.max_consistency,
    }),
    translate('scoreAvailability', {
      value: score.availability,
      max: score.max_availability,
      freeSlot: score.free_slot,
      queue: score.queue,
      uploadSpeed: score.upload_speed,
    }),
  ];
  if (score.inconsistent || score.warning) {
    const warning = score.warning?.trim() || translate('scoreInconsistentWarning');
    lines.push(translate('scoreWarning', { warning }));
  }
  return lines.join('\n');
}

export function formatBpm(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value <= 0) return '—';
  const rounded = Math.round(value * 10) / 10;
  return Number.isInteger(rounded) ? String(rounded) : rounded.toFixed(1);
}

export function formatKey(
  keyName: string | null | undefined,
  camelot: string | null | undefined = null,
): string {
  const musical = keyName?.trim() ?? '';
  const notation = camelot?.trim() ?? '';
  if (musical && notation) return `${musical} (${notation})`;
  return musical || notation || '—';
}

export function formatSource(source: string | null | undefined): string {
  const trimmed = source?.trim();
  return trimmed ? trimmed : '—';
}

export function formatConfidence(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  const clamped = Math.max(0, Math.min(1, value));
  return `${Math.round(clamped * 100)}%`;
}

export function parseMinScore(raw: string | number | null | undefined): ParsedInput<number | null> {
  if (raw === null || raw === undefined) return { value: null, valid: true };
  const trimmed = String(raw).trim();
  if (!trimmed) return { value: null, valid: true };
  const parsed = Number(trimmed);
  if (!Number.isInteger(parsed) || parsed < 0 || parsed > SCORE_MAX) {
    return { value: null, valid: false };
  }
  return { value: parsed, valid: true };
}

export function parseBpm(raw: string | number | null | undefined): ParsedInput<number | null> {
  if (raw === null || raw === undefined) return { value: null, valid: true };
  const trimmed = String(raw).trim();
  if (!trimmed) return { value: null, valid: true };
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed) || parsed < MIN_BPM || parsed > MAX_BPM) {
    return { value: null, valid: false };
  }
  return { value: parsed, valid: true };
}

export function parseKey(raw: string | null | undefined): ParsedInput<string | null> {
  const trimmed = raw?.trim() ?? '';
  if (!trimmed) return { value: null, valid: true };
  if (trimmed.length > MAX_KEY_LENGTH || /[\u0000-\u001f\u007f]/.test(trimmed)) {
    return { value: null, valid: false };
  }
  return { value: trimmed, valid: true };
}
