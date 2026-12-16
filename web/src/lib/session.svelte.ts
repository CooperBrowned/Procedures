import { ApiError, getMe, type Me } from './api';
import { readCached } from './offline/cache';

class Session {
  me = $state<Me | null>(null);
  loaded = $state(false);

  async refresh() {
    const asked = getMe();
    // NFR-06: whoever was signed in here last time shows at once; the server's answer follows
    // (signed out since: the sign-in page replaces it).
    if (!this.loaded) {
      const saved = await readCached<Me>('/api/me').catch(() => undefined);
      if (saved && !this.loaded) {
        this.me = saved;
        this.loaded = true;
      }
    }
    try {
      const me = await asked;
      if (JSON.stringify(me) !== JSON.stringify(this.me)) this.me = me;
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 401)) console.error(e);
      this.me = null;
    } finally {
      this.loaded = true;
    }
  }
}

export const session = new Session();
