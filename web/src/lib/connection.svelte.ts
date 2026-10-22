// OFF-05: connection state is always visible; `unsynced` is the outbox count.

class Connection {
  online = $state(navigator.onLine);
  unsynced = $state(0);

  constructor() {
    addEventListener('online', () => (this.online = true));
    addEventListener('offline', () => (this.online = false));
  }
}

export const connection = new Connection();
