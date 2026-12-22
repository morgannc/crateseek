import { describe, expect, it } from 'vitest';
import { splitSearchPath } from './search-path';

describe('splitSearchPath', () => {
  it('splits Unix paths', () => {
    expect(splitSearchPath('Music/Miles Davis/Blue in Green.flac')).toEqual({
      folder: 'Music/Miles Davis',
      file: 'Blue in Green.flac',
    });
  });

  it('splits Windows paths', () => {
    expect(splitSearchPath('Music\\Miles Davis\\Blue in Green.flac')).toEqual({
      folder: 'Music\\Miles Davis',
      file: 'Blue in Green.flac',
    });
  });

  it('handles mixed separators', () => {
    expect(splitSearchPath('Music\\Miles Davis/Blue in Green.flac')).toEqual({
      folder: 'Music\\Miles Davis',
      file: 'Blue in Green.flac',
    });
  });

  it('returns an empty folder when there is no separator', () => {
    expect(splitSearchPath('Blue in Green.flac')).toEqual({
      folder: '',
      file: 'Blue in Green.flac',
    });
  });

  it('handles empty paths', () => {
    expect(splitSearchPath('')).toEqual({ folder: '', file: '' });
  });

  it('handles trailing separators and rootless paths', () => {
    expect(splitSearchPath('Music/Miles/')).toEqual({ folder: 'Music', file: 'Miles' });
    expect(splitSearchPath('/Blue in Green.flac')).toEqual({
      folder: '',
      file: 'Blue in Green.flac',
    });
    expect(splitSearchPath('C:\\Music\\track.mp3')).toEqual({
      folder: 'C:\\Music',
      file: 'track.mp3',
    });
  });
});
