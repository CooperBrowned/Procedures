// OFF-06: ask the browser to keep this app's storage, and spot iPhones/iPads using Safari without
// installing to the Home Screen (iOS clears website data for sites not used for a while).

import { startBackgroundCache } from './cache';
import { storage } from '../storage.svelte';
import { startOutbox } from './outbox.svelte';

class DeviceStorage {
  /** null until asked; false means the browser may clear offline data under storage pressure. */
  persisted = $state<boolean | null>(null);
  showInstallHint = $state(false);
  /** install-app-offline.md: running as the installed app (then "Install the app" is hidden). */
  standalone = $state(false);
  ios = $state(false);
  /** Chrome/Edge's install prompt, kept for the account menu's Install the app. */
  installPrompt = $state<(Event & { prompt: () => Promise<void>; userChoice: Promise<{ outcome: string }> }) | null>(null);

  constructor() {
    if (typeof window === 'undefined') return;
    window.addEventListener('beforeinstallprompt', (e) => {
      e.preventDefault();
      this.installPrompt = e as DeviceStorage['installPrompt'];
    });
    window.addEventListener('appinstalled', () => {
      this.installPrompt = null;
      this.standalone = true;
    });
  }

  /** True when the browser's own install prompt was shown (else the caller explains the steps). */
  async install(): Promise<boolean> {
    const p = this.installPrompt;
    if (!p) return false;
    await p.prompt();
    const { outcome } = await p.userChoice;
    if (outcome === 'accepted') this.installPrompt = null;
    return true;
  }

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
    this.ios = ios;
    this.standalone = standalone;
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
