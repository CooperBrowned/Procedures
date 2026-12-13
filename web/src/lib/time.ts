// SYNC-07: times are stored in UTC and shown in the viewer's own timezone.

const formatter = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

export function formatTime(ms: number | null | undefined): string {
  return ms == null ? '' : formatter.format(new Date(ms));
}

const day = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' });

/** "just now", "5 min ago", "3 h ago", "yesterday", then the date: for lists of recent things. */
export function ago(ms: number, now = Date.now()): string {
  const s = Math.max(0, (now - ms) / 1000);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  if (ms >= today.getTime()) return `${Math.floor(s / 3600)} h ago`;
  if (ms >= today.getTime() - 86_400_000) return 'yesterday';
  return day.format(new Date(ms));
}
