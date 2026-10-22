<script lang="ts">
  import { signInUrl } from '../lib/api';
  import { router } from '../lib/router.svelte';
</script>

<section class="card narrow stack">
  <h1>Procedures</h1>
  <p>Write step-by-step procedures and run them with your team, online or offline.</p>
  <a class="button primary" href={signInUrl(router.path)}>Sign in with Google</a>
</section>
