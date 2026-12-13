<script lang="ts" module>
  // A small, consistent icon set (24px grid, 1.75px strokes), so lists and buttons don't depend
  // on emoji, which look different on every platform.
  const paths: Record<string, string> = {
    folder: 'M3.5 7.5a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z',
    doc: 'M7 3.5h6.5L18.5 8.5v11a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1zM13.5 3.5V8.5h5M9 12.5h6M9 16h6',
    chevron: 'M9.5 6l6 6-6 6',
    run: 'M8 5.5v13l10.5-6.5z',
    rev: 'M6 4.5h12v15H6zM9 9h6M9 12.5h6M9 16h3.5',
    // Workspace: three stacked trays.
    workspace: 'M4 6.5h16v4H4zM4 13.5h16v4H4zM8 8.5h2M8 15.5h2',
    // Part: a box. Stock item: a tag.
    part: 'M12 3.5l7.5 4v9l-7.5 4-7.5-4v-9zM4.5 7.5l7.5 4 7.5-4M12 11.5v9',
    item: 'M3.5 12V4.5a1 1 0 0 1 1-1H12l8.5 8.5-8.5 8.5zM8 8h.5',
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: string; size?: number } = $props();
</script>

<svg class="icon icon-{name}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">
  <path d={paths[name]} />
</svg>
