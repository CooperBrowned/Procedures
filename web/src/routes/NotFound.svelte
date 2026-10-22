<script lang="ts">
  import { navigate } from '../lib/router.svelte';
</script>

<section class="card narrow stack">
  <h1>Not found</h1>
  <p>This page doesn't exist, or you don't have access to it.</p>
  <a class="button" href="/" onclick={navigate}>Go to My Procedures</a>
</section>
