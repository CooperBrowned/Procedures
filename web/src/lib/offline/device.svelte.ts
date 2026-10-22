// OFF-06: ask the browser to keep this app's storage, and spot iPhones/iPads using Safari without
// installing to the Home Screen (iOS clears website data for sites not used for a while).

import { startBackgroundCache } from './cache';
import { storage } from '../storage.svelte';
import { startOutbox } from './outbox.svelte';

class DeviceStorage {
  /** null until asked; false means the browser may clear offline data under storage pressure. */
  persisted = $state<boolean | null>(null);
  showInstallHint = $state(false);

  async start() {
    startOutbox();
    startBackgroundCache();
    storage.start();
    try {
      if (navigator.storage?.persisted && (await navigator.storage.persisted())) this.persisted = true;
      else if (navigator.storage?.persist) this.persisted = await navigator.storage.persist();
    } catch {
      this.persisted = false;
    }
    const ios = /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
    const standalone = matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
    let dismissed = false;
    try {
      dismissed = localStorage.getItem('procedures.install-hint') === 'dismissed';
    } catch {
      // ignore
    }
    this.showInstallHint = ios && !standalone && !dismissed;
  }

  dismissInstallHint() {
    this.showInstallHint = false;
    try {
      localStorage.setItem('procedures.install-hint', 'dismissed');
    } catch {
      // ignore
    }
  }
}

export const deviceStorage = new DeviceStorage();
