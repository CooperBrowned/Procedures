import { ApiError, getMe, type Me } from './api';

class Session {
  me = $state<Me | null>(null);
  loaded = $state(false);

  async refresh() {
    try {
      this.me = await getMe();
    } catch (e) {
      if (!(e instanceof ApiError && e.status === 401)) console.error(e);
      this.me = null;
    } finally {
      this.loaded = true;
    }
  }
}

export const session = new Session();
