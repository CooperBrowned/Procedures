<script lang="ts">
  // The rocket-check mark. Uses the text color, so it works in light and dark mode.
  let { size = 24, label = '' }: { size?: number; label?: string } = $props();
</script>

<svg
  class="logo"
  viewBox="65.5 68.5 376 376"
  width={size}
  height={size}
  fill="currentColor"
  role={label ? 'img' : undefined}
  aria-label={label || undefined}
  aria-hidden={label ? undefined : 'true'}
>
  <g transform="translate(224 326) rotate(45)">
    <path fill-rule="evenodd" d="M-36 -14 L-36 -150 C-36 -214 -18 -262 0 -296 C18 -262 36 -214 36 -150 L36 -14 Z M-19 -140 a19 19 0 1 0 38 0 a19 19 0 1 0 -38 0 Z" />
    <path d="M45 -100 L102 -14 L45 -14 Z" />
    <path d="M-45 -84 L-88 -14 L-45 -14 Z" />
    <path d="M-132 4 H36 V66 H-132 A31 31 0 0 1 -132 4 Z" />
  </g>
</svg>
