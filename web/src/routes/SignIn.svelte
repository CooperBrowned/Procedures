<script lang="ts">
  import { signInUrl } from '../lib/api';
  import Logo from '../lib/components/Logo.svelte';
  import { navigate, router } from '../lib/router.svelte';

  // The public home page: what the app is, and the way in. Google's consent-screen review checks
  // that it describes the app and links the privacy policy.
  const features = [
    { title: 'Write it once', text: 'Steps, substeps, photos and the checks each step needs: checkboxes, measurements with limits, text and photos.' },
    { title: 'Run it anywhere', text: 'Work through a procedure on your phone or computer, together in real time, and keep going with no signal.' },
    { title: 'Keep the record', text: 'Every run is numbered and every change is kept in a tamper-evident history you can export.' },
  ];

  // AUTH-09: the server sends a refused sign-up back here. Drop the flag from the address so a
  // reload or a later visit doesn't repeat the message.
  const query = new URLSearchParams(location.search);
  const inviteOnly = query.get('signin') === 'invite-only';
  // Where they were going (an invite link, a shared procedure), same rules as the server's.
  const back = query.get('return');
  const returnPath = back && back.startsWith('/') && !back.startsWith('//') && !back.includes('\\') ? back : router.path;
  const fromInvite = returnPath.startsWith('/join/');
  if (inviteOnly) history.replaceState(history.state, '', returnPath);
</script>

<section class="landing">
  <div class="landing-hero">
    <span class="landing-mark"><Logo size={64} /></span>
    <h1>Procedures</h1>
    <p class="landing-tagline">Write step-by-step procedures and run them with your team, online or offline.</p>
    {#if inviteOnly}
      <div class="notice landing-notice" role="alert">
        {#if fromInvite}
          <strong>That Google account can’t join.</strong> Your invite link is still good, but this site only creates accounts for certain
          email addresses, and that one isn’t on the list. Sign in again with your school or team Google account.
        {:else}
          <strong>This site is invite-only.</strong> That Google account isn't on the list, so no account was created. Ask someone who uses
          Procedures here to share a procedure with your email address, then sign in again, or choose a different Google account.
        {/if}
      </div>
    {/if}
    <a class="button primary landing-cta" href={signInUrl(returnPath)}>{inviteOnly ? 'Sign in with another account' : 'Sign in with Google'}</a>
    <p class="muted small">
      By signing in you agree to the <a href="/terms" onclick={navigate}>Terms of Service</a> and
      <a href="/privacy" onclick={navigate}>Privacy Policy</a>.
    </p>
  </div>

  <ul class="landing-features">
    {#each features as f (f.title)}
      <li class="card">
        <h2>{f.title}</h2>
        <p class="muted">{f.text}</p>
      </li>
    {/each}
  </ul>

  <footer class="site-footer">
    <a href="/privacy" onclick={navigate}>Privacy Policy</a>
    <span aria-hidden="true">·</span>
    <a href="/terms" onclick={navigate}>Terms of Service</a>
  </footer>
</section>
