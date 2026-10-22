// UI-04: follow the system setting, with a manual override remembered per device.

export type ThemePreference = 'system' | 'light' | 'dark';
const KEY = 'procedures.theme';

export function loadThemePreference(): ThemePreference {
  try {
    const v = localStorage.getItem(KEY);
    if (v === 'light' || v === 'dark' || v === 'system') return v;
  } catch {
    // storage unavailable (private mode): fall through to system
  }
  return 'system';
}

export function saveThemePreference(p: ThemePreference): void {
  try {
    localStorage.setItem(KEY, p);
  } catch {
    // ignore
  }
  applyTheme(p);
}

export function applyTheme(p: ThemePreference): void {
  if (p === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = p;
}
