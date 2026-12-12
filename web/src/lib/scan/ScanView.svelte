<script lang="ts">
  import jsQR from 'jsqr';
  import { onDestroy, onMount } from 'svelte';

  // LBL-04: the camera, decoded in the page with a bundled decoder (iOS Safari has no
  // BarcodeDetector). Typing the code works too, for a label the camera can't read.
  let { onscan, prompt = 'Point the camera at a label’s QR code.' }: { onscan: (text: string) => void; prompt?: string } = $props();

  let video: HTMLVideoElement | undefined = $state();
  let stream: MediaStream | null = null;
  let frame = 0;
  let cameraError = $state('');
  let typed = $state('');
  // A dialog starts on its first field, which on a phone pops the keyboard over the camera. Touch
  // screens start on the camera view instead; with a mouse, the field keeps focus so a USB
  // scanner (which types the code) works straight away.
  const typeFirst = typeof matchMedia === 'function' && matchMedia('(pointer: fine)').matches;
  let last = { text: '', at: 0 };
  const canvas = document.createElement('canvas');
  const ctx = canvas.getContext('2d', { willReadFrequently: true });

  function found(text: string) {
    const now = Date.now();
    // The same label stays in view for a while: report it once.
    if (text === last.text && now - last.at < 2_000) return;
    last = { text, at: now };
    navigator.vibrate?.(40);
    onscan(text);
  }

  function tick() {
    frame = requestAnimationFrame(tick);
    const v = video;
    if (!v || v.readyState < 2 || !ctx || !v.videoWidth) return;
    const scale = Math.min(1, 640 / v.videoWidth);
    canvas.width = Math.round(v.videoWidth * scale);
    canvas.height = Math.round(v.videoHeight * scale);
    ctx.drawImage(v, 0, 0, canvas.width, canvas.height);
    const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const r = jsQR(img.data, img.width, img.height, { inversionAttempts: 'dontInvert' });
    if (r?.data) found(r.data);
  }

  onMount(async () => {
    if (!navigator.mediaDevices?.getUserMedia) {
      cameraError = 'This browser can’t use the camera here. Type the code instead.';
      return;
    }
    try {
      stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: { ideal: 'environment' } }, audio: false });
      if (!video) return;
      video.srcObject = stream;
      await video.play();
      frame = requestAnimationFrame(tick);
    } catch {
      cameraError = 'The camera isn’t available. Allow camera access for this site, or type the code.';
    }
  });

  onDestroy(() => {
    cancelAnimationFrame(frame);
    stream?.getTracks().forEach((t) => t.stop());
  });

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (typed.trim()) found(typed.trim());
    typed = '';
  }
</script>

<div class="stack-tight scan-view" tabindex="-1" data-autofocus={typeFirst ? undefined : true}>
  {#if cameraError}
    <p class="small muted" role="status">{cameraError}</p>
  {:else}
    <p class="small muted">{prompt}</p>
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={video} class="scan-video" playsinline muted autoplay></video>
  {/if}
  <form class="row" onsubmit={submit}>
    <label class="grow">
      <span class="sr-only">Label code</span>
      <input bind:value={typed} data-autofocus={typeFirst ? true : undefined} placeholder="Or type the code under the QR" autocomplete="off" autocapitalize="off" />
    </label>
    <button class="button">Go</button>
  </form>
</div>
