import { describe, expect, it } from 'vitest';
import { t } from './i18n.svelte';
import { translationKeys } from './i18n.svelte';

describe('i18n', () => {
  it('has the same keys in English and French', () => {
    expect(translationKeys('fr')).toEqual(translationKeys('en'));
  });

  it('interpolates variables', () => {
    expect(t('searchResultsCount', { count: 12 })).toBe('12 results');
  });
});
