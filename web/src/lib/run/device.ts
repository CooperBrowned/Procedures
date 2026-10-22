// This device's identity and clock, kept across launches (OFF-04, SYNC-05).

import { HlcClock, uuidv7, type Hlc } from '../ids';
import { EventFactory } from './events';

const DEVICE_KEY = 'procedures.device';
const CLOCK_KEY = 'procedures.hlc';

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // storage unavailable; the clock still works for this session
  }
}

function deviceId(): string {
  let id = read(DEVICE_KEY);
  if (!id) {
    id = uuidv7();
    write(DEVICE_KEY, id);
  }
  return id;
}

function savedClock(): HlcClock {
  try {
    const last = JSON.parse(read(CLOCK_KEY) ?? 'null') as Hlc | null;
    if (last && typeof last.ms === 'number' && typeof last.c === 'number') return new HlcClock(last);
  } catch {
    // ignore
  }
  return new HlcClock();
}

export const events = new EventFactory(deviceId(), savedClock(), (last) => write(CLOCK_KEY, JSON.stringify(last)));
