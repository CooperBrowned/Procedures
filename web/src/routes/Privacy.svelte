<script lang="ts">
  import { navigate } from '../lib/router.svelte';
  import { siteInfo } from '../lib/siteInfo.svelte';

  // Plain-language privacy policy describing what this app actually stores (see migrations/ and
  // crates/worker). Keep it in step with the code; review it before relying on it legally.
  siteInfo.load();
  const site = typeof location !== 'undefined' ? location.host : 'this site';
</script>

<article class="legal card">
  <h1>Privacy Policy</h1>
  <p class="muted small">Effective 23 October 2026</p>

  <p>
    This policy explains what information Procedures at <strong>{site}</strong> collects, how it's used and who can see it. "We" means
    {siteInfo.operator ?? 'the people who run this site'}.
  </p>

  <h2>What we collect</h2>
  <ul>
    <li>
      <strong>Your Google account basics.</strong> When you sign in with Google we receive your name, email address and Google account ID
      (the <code>openid</code>, <code>email</code> and <code>profile</code> permissions). We don't receive your password and don't access your
      Gmail, Drive, contacts or anything else in your Google account.
    </li>
    <li>
      <strong>What you create.</strong> Procedures, folders, revisions, runs, the values you record, comments and photos, plus who created or
      changed each one and when.
    </li>
    <li>
      <strong>Photo metadata.</strong> Photos keep the information your camera stored in them, which can include the time, the camera model and
      the <strong>GPS location</strong> where the photo was taken. Anyone who can view a procedure can see its photos and their metadata.
    </li>
    <li>
      <strong>An activity log.</strong> Sign-ins, sharing changes, locking revisions, starting and completing runs and similar actions are
      recorded with who did them and when. If this site is invite-only and you try to sign in without an invitation, we record the email
      address you tried and when, so the people who run it can see who asked for access; no account is created.
    </li>
    <li>
      <strong>Technical data.</strong> A session cookie keeps you signed in (30 days). To limit abuse, sign-in attempts are counted per IP
      address. Our hosting provider keeps request logs (address, time, the page or API called) for up to 3 days.
    </li>
    <li>
      <strong>On your device.</strong> So the app works offline, copies of procedures and runs you've opened are stored in your browser for up to
      30 days, or longer if you choose "Keep offline". You can clear them in Settings.
    </li>
  </ul>

  <h2>How we use it</h2>
  <p>
    Only to run the app: to sign you in, show you what you have access to, let you share and collaborate, and keep the history of procedures
    and runs. We don't sell your information, show ads, or use analytics or tracking services.
  </p>

  <h2>Who can see your information</h2>
  <ul>
    <li>People you share a procedure or folder with, including people in your organization if you share with it.</li>
    <li>Your name may be shown to people you work with, for example as the author of a step or the person who completed it.</li>
    <li>Administrators manage organizations and other administrators. Being an administrator doesn't give access to anyone's procedures.</li>
    <li>
      Service providers that host the app: Cloudflare (servers, database and photo storage) and Google (sign-in). They process data on our
      behalf under their own terms.
    </li>
    <li>We may disclose information if required by law.</li>
  </ul>

  <h2>How long we keep it</h2>
  <p>
    Procedures is a record-keeping tool. To keep records trustworthy, procedures, revisions, runs, their history and the activity log are
    <strong>kept permanently</strong>; they can be marked inactive, but not deleted from within the app. Your account details are kept while
    the records that refer to you exist. To ask about your data, including a copy or removal of your personal details, contact us below; we'll
    tell you what we can remove without breaking other people's records.
  </p>

  <h2>Google user data</h2>
  <p>
    Procedures' use of information received from Google APIs adheres to the
    <a href="https://developers.google.com/terms/api-services-user-data-policy" target="_blank" rel="noopener noreferrer"
      >Google API Services User Data Policy</a
    >, including the Limited Use requirements.
  </p>

  <h2>Security</h2>
  <p>
    All traffic uses HTTPS. Session cookies can't be read by scripts, and access is checked on the server for every request. No system is
    perfectly secure, but we work to protect your information.
  </p>

  <h2>Children</h2>
  <p>Procedures isn't intended for children under 13, and we don't knowingly collect their information.</p>

  <h2>Changes</h2>
  <p>If this policy changes, we'll update it here and change the date at the top.</p>

  <h2>Contact</h2>
  <p>
    {#if siteInfo.contactEmail}
      Questions or requests: <a href={`mailto:${siteInfo.contactEmail}`}>{siteInfo.contactEmail}</a>.
    {:else}
      Questions or requests: contact the person who invited you to Procedures, or the site's administrator.
    {/if}
  </p>

  <p class="small"><a href="/terms" onclick={navigate}>Terms of Service</a> · <a href="/" onclick={navigate}>Home</a></p>
</article>
