// Who runs this deployment, for the legal pages. Configured in Cloudflare (SUPPORT_EMAIL,
// OPERATOR_NAME) rather than in the code, so no address ends up in the public repo.

class SiteInfo {
  contactEmail = $state<string | null>(null);
  operator = $state<string | null>(null);
  private loaded = false;

  load() {
    if (this.loaded) return;
    this.loaded = true;
    fetch('/api/public/info')
      .then((r) => (r.ok ? r.json() : null))
      .then((d) => {
        this.contactEmail = d?.contact_email ?? null;
        this.operator = d?.operator ?? null;
      })
      .catch(() => {});
  }
}

export const siteInfo = new SiteInfo();
