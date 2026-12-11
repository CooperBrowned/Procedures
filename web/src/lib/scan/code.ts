/** LBL-04: the short code in a scanned label (`…/q/{code}`) or a typed one, else null. */
export function codeFrom(text: string): string | null {
  const t = text.trim();
  try {
    const u = new URL(t);
    const m = u.pathname.match(/^\/q\/([2-9a-z]{8})\/?$/i);
    if (m) return m[1]!.toLowerCase();
  } catch {
    // not a URL
  }
  return /^[2-9a-hjkmnp-z]{8}$/i.test(t) ? t.toLowerCase() : null;
}
