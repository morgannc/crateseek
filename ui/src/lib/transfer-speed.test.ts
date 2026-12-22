import { describe, expect, it } from 'vitest';
import { TransferSpeedTracker } from './transfer-speed';

describe('TransferSpeedTracker', () => {
  it('reports no speed on the first sample and computes bytes per second afterwards', () => {
    const tracker = new TransferSpeedTracker();
    expect(tracker.update([{ id: 1, offset: 1000, state: 'transferring' }], 0).get(1)).toBeUndefined();
    const speeds = tracker.update([{ id: 1, offset: 3000, state: 'transferring' }], 1000);
    expect(speeds.get(1)).toBe(2000);
  });

  it('handles unchanged offsets, clock regressions and zero deltas', () => {
    const tracker = new TransferSpeedTracker();
    tracker.update([{ id: 1, offset: 1000, state: 'transferring' }], 1000);
    expect(tracker.update([{ id: 1, offset: 1000, state: 'transferring' }], 2000).has(1)).toBe(false);
    tracker.update([{ id: 1, offset: 2000, state: 'transferring' }], 3000);
    expect(tracker.update([{ id: 1, offset: 3000, state: 'transferring' }], 3000).has(1)).toBe(false);
    tracker.update([{ id: 1, offset: 4000, state: 'transferring' }], 2000);
    expect(tracker.update([{ id: 1, offset: 5000, state: 'transferring' }], 2500).get(1)).toBe(2000);
    expect(tracker.update([{ id: 1, offset: 4000, state: 'transferring' }], 3000).has(1)).toBe(false);
  });

  it('clears speed when a transfer leaves transferring and tracks multiple ids independently', () => {
    const tracker = new TransferSpeedTracker();
    tracker.update(
      [
        { id: 1, offset: 0, state: 'transferring' },
        { id: 2, offset: 0, state: 'transferring' },
      ],
      0,
    );
    const speeds = tracker.update(
      [
        { id: 1, offset: 1000, state: 'transferring' },
        { id: 2, offset: 4000, state: 'transferring' },
      ],
      1000,
    );
    expect(speeds.get(1)).toBe(1000);
    expect(speeds.get(2)).toBe(4000);
    const after = tracker.update(
      [
        { id: 1, offset: 2000, state: 'completed' },
        { id: 2, offset: 5000, state: 'paused' },
      ],
      2000,
    );
    expect(after.size).toBe(0);
    expect(
      tracker.update([{ id: 1, offset: 3000, state: 'transferring' }], 3000).has(1),
    ).toBe(false);
  });
});
