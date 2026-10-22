// SYNC-07: times are stored in UTC and shown in the viewer's own timezone.

const formatter = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

export function formatTime(ms: number | null | undefined): string {
  return ms == null ? '' : formatter.format(new Date(ms));
}
