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
    // The workspace tabs (WorkspaceTabs.svelte). Lists use the same ones, so a procedure, a part
    // or a stock item looks like the tab it lives under.
    home: 'M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z',
    procedures: 'M9 5h10M9 12h10M9 19h10M3.5 5l1.2 1.2L7 4M3.5 12l1.2 1.2L7 11M3.5 19l1.2 1.2L7 18',
    parts: 'M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1',
    stock: 'M3 8 12 4l9 4-9 4zM3 8v8l9 4 9-4V8M12 12v8',
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 20, weight = 1.75 }: { name: string; size?: number; weight?: number } = $props();
</script>

<svg class="icon icon-{name}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" fill="none" stroke="currentColor" stroke-width={weight} stroke-linecap="round" stroke-linejoin="round">
  <path d={paths[name]} />
</svg>
