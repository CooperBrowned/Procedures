<script lang="ts">
  import ImageViewer from '../components/ImageViewer.svelte';
  import { uploadPartPhoto } from '../images/upload';
  import { feedback } from '../ui/feedback.svelte';

  // PART-04: up to 20 photos per part (a designed part's per revision). Compressed on this
  // device with their metadata kept (IMG-01, IMG-05), then stored content-addressed.
  let {
    workspaceId,
    name,
    photos,
    editable,
    onsave,
  }: { workspaceId: string; name: string; photos: string[]; editable: boolean; onsave: (list: string[]) => Promise<void> } = $props();

  const MAX = 20;
  let busy = $state(false);
  let viewing = $state<{ src: string; alt: string } | null>(null);
  const src = (sha: string) => `/api/images/${encodeURIComponent(sha)}`;

  async function add(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const files = [...(input.files ?? [])].slice(0, MAX - photos.length);
    input.value = '';
    if (!files.length) return;
    busy = true;
    try {
      const added: string[] = [];
      for (const f of files) {
        if (!f.type.startsWith('image/')) throw new Error(`${f.name} isn’t an image.`);
        added.push(await uploadPartPhoto(workspaceId, f));
      }
      await onsave([...photos, ...added.filter((s, i) => !photos.includes(s) && added.indexOf(s) === i)]);
    } catch (err) {
      feedback.toast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      busy = false;
    }
  }

  async function move(i: number, by: number) {
    const next = [...photos];
    const [x] = next.splice(i, 1);
    next.splice(i + by, 0, x!);
    await onsave(next).catch((err) => feedback.toast(err instanceof Error ? err.message : String(err), 'error'));
  }

  async function remove(i: number) {
    await onsave(photos.filter((_, j) => j !== i)).catch((err) => feedback.toast(err instanceof Error ? err.message : String(err), 'error'));
  }
</script>

{#if photos.length || editable}
  <h2>Photos</h2>
  {#if photos.length}
    <ul class="photo-grid">
      {#each photos as sha, i (sha)}
        <li>
          <button class="photo-thumb" onclick={() => (viewing = { src: src(sha), alt: `${name}, photo ${i + 1}` })} aria-label={`View photo ${i + 1} of ${name}`}>
            <img src={src(sha)} alt="" loading="lazy" />
          </button>
          {#if editable}
            <div class="row photo-actions">
              {#if i > 0}<button class="button icon" aria-label={`Move photo ${i + 1} earlier`} onclick={() => move(i, -1)}>‹</button>{/if}
              {#if i < photos.length - 1}<button class="button icon" aria-label={`Move photo ${i + 1} later`} onclick={() => move(i, 1)}>›</button>{/if}
              <button class="button icon" aria-label={`Remove photo ${i + 1}`} onclick={() => remove(i)}>×</button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted small">None yet.</p>
  {/if}
  {#if editable && photos.length < MAX}
    <label class="button add-image" class:busy>
      {busy ? 'Uploading…' : 'Add photos'}
      <input type="file" accept="image/*" multiple class="sr-only" aria-label={`Add photos of ${name}`} disabled={busy} onchange={add} />
    </label>
  {/if}
{/if}

<ImageViewer bind:image={viewing} />
