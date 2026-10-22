// Per-device run preferences, remembered between runs.

const KEY = 'procedures.keep-full-photos';

class RunPrefs {
  /** IMG-03: upload the original as well as the compressed copy. */
  keepFull = $state(read());

  setKeepFull(on: boolean) {
    this.keepFull = on;
    try {
      localStorage.setItem(KEY, on ? '1' : '0');
    } catch {
      // private mode: just for this session
    }
  }
}

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === '1';
  } catch {
    return false;
  }
}

export const runPrefs = new RunPrefs();
