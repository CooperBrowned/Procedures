// OFF-01: registers the service worker. When a new app version has been downloaded, the old one
// keeps running until the user chooses to reload, so nothing changes mid-task.
import { registerSW } from 'virtual:pwa-register';

class AppUpdate {
  available = $state(false);
  private apply: ((reload?: boolean) => Promise<void>) | null = null;

  start() {
    if (!('serviceWorker' in navigator)) return;
    this.apply = registerSW({
      onNeedRefresh: () => (this.available = true),
      onRegisterError: (e) => console.error('service worker registration failed', e),
    });
  }

  /** Activate the waiting version and reload into it. */
  async reload() {
    if (this.apply) await this.apply(true);
    else location.reload();
  }
}

export const appUpdate = new AppUpdate();
