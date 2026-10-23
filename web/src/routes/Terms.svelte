<script lang="ts">
  import { navigate } from '../lib/router.svelte';
  import { siteInfo } from '../lib/siteInfo.svelte';

  // Plain-language terms of service. Review before relying on them legally.
  siteInfo.load();
  const site = typeof location !== 'undefined' ? location.host : 'this site';
</script>

<article class="legal card">
  <h1>Terms of Service</h1>
  <p class="muted small">Effective 23 October 2026</p>

  <p>
    These terms apply to Procedures at <strong>{site}</strong>, run by {siteInfo.operator ?? 'the people who run this site'} ("we"). By
    signing in you agree to them.
  </p>

  <h2>Using Procedures</h2>
  <ul>
    <li>You sign in with a Google account and are responsible for what happens under your account.</li>
    <li>
      Don't use Procedures for anything illegal, to upload content you don't have the right to share, to try to access other people's data, or
      to disrupt the service.
    </li>
    <li>We may suspend accounts that break these terms or put the service or other users at risk.</li>
  </ul>

  <h2>Your content</h2>
  <p>
    You keep ownership of the procedures, records, comments and photos you add. You let us store, process and show them to the people you
    share them with, as needed to run the service. Share only what you're allowed to share, and remember that photos can include their
    location (see the <a href="/privacy" onclick={navigate}>Privacy Policy</a>).
  </p>

  <h2>Records are permanent</h2>
  <p>
    Procedures keeps a permanent, tamper-evident history. Locked revisions can't be edited, and procedures, runs and their history can be marked
    inactive but not deleted. Check your work before locking a revision or completing a run.
  </p>

  <h2>Safety is your responsibility</h2>
  <p>
    Procedures is a tool for writing down and following procedures. It doesn't check that a procedure is correct, complete or safe. You're
    responsible for the procedures you write and follow, and for following the safety rules, laws and manufacturer instructions that apply to
    your work.
  </p>

  <h2>No warranty</h2>
  <p>
    Procedures is provided "as is", without warranties of any kind. We aim to keep it running and your data safe, but we don't promise it will
    always be available, error-free or that data will never be lost. Keep exports of anything critical.
  </p>

  <h2>Limitation of liability</h2>
  <p>
    To the extent the law allows, we aren't liable for indirect or consequential losses, or for loss of data, arising from your use of
    Procedures.
  </p>

  <h2>Changes</h2>
  <p>We may change the service or these terms. If the terms change, we'll update them here and change the date at the top.</p>

  <h2>Contact</h2>
  <p>
    {#if siteInfo.contactEmail}
      <a href={`mailto:${siteInfo.contactEmail}`}>{siteInfo.contactEmail}</a>
    {:else}
      Contact the person who invited you to Procedures, or the site's administrator.
    {/if}
  </p>

  <p class="small"><a href="/privacy" onclick={navigate}>Privacy Policy</a> · <a href="/" onclick={navigate}>Home</a></p>
</article>
