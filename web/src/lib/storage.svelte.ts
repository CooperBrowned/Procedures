// IMG-08: the shared image storage meter, shown to everyone. At 90% a warning, at 98% uploads
// stop (photos wait on the device) while everything else keeps working.

import { storageMeter, type StorageMeter } from './images/upload';

class Storage {
  meter = $state<StorageMeter | null>(null);
  private timer: ReturnType<typeof setInterval> | null = null;

  async refresh() {
    try {
      this.meter = await storageMeter();
    } catch {
      // offline: keep the last reading
    }
  }

  start() {
    if (this.timer) return;
    this.refresh();
    this.timer = setInterval(() => this.refresh(), 10 * 60 * 1000);
  }

  get percent(): number {
    return this.meter ? (this.meter.used_bytes / this.meter.cap_bytes) * 100 : 0;
  }
}

export const storage = new Storage();
