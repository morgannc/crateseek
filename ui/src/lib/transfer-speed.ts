export interface TransferSpeedInput {
  id: number;
  offset: number;
  state: string;
}

interface SpeedSample {
  offset: number;
  at: number;
}

export class TransferSpeedTracker {
  private samples = new Map<number, SpeedSample>();

  update(transfers: readonly TransferSpeedInput[], now: number): Map<number, number> {
    const speeds = new Map<number, number>();
    const active = new Set<number>();
    for (const transfer of transfers) {
      if (transfer.state !== 'transferring') {
        this.samples.delete(transfer.id);
        continue;
      }
      active.add(transfer.id);
      const previous = this.samples.get(transfer.id);
      this.samples.set(transfer.id, { offset: transfer.offset, at: now });
      if (!previous) continue;
      const elapsed = (now - previous.at) / 1000;
      const bytes = transfer.offset - previous.offset;
      if (elapsed <= 0 || bytes <= 0) continue;
      speeds.set(transfer.id, bytes / elapsed);
    }
    for (const id of [...this.samples.keys()]) {
      if (!active.has(id)) this.samples.delete(id);
    }
    return speeds;
  }

  reset(): void {
    this.samples.clear();
  }
}
