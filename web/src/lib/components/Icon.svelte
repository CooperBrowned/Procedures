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
    // A class and its instances: one thing, then several of it. A procedure is a checklist and
    // its runs a stack of them; a part is a machined block and stock several blocks.
    procedures: 'M7 3.5h10a2 2 0 0 1 2 2v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM8.3 9.3l1.4 1.4 2.6-2.6M14 9.5h2M8.3 15.3l1.4 1.4 2.6-2.6M14 15.5h2',
    runs: 'M5.5 7h9a2 2 0 0 1 2 2v10.5a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM6.8 12l1.3 1.3 2.4-2.4M12 12.2h2M6.8 17l1.3 1.3 2.4-2.4M12 17.2h2M8 4.5a2 2 0 0 1 2-2h8.5a2 2 0 0 1 2 2V15a2 2 0 0 1-2 2',
    parts: 'M12 4.5 20 9.1V15l-8 4.6L4 15V9.1zM4 9.1l8 4.6 8-4.6M12 13.7v5.9M8.8 9.1a3.2 1.85 0 1 0 6.4 0a3.2 1.85 0 1 0-6.4 0',
    stock: 'M8.5 10 14 13.2v4.5L8.5 20.9 3 17.7v-4.5zM3 13.2l5.5 3.2 5.5-3.2M8.5 16.4v4.5M15.5 10 21 13.2v4.5l-5.5 3.2M21 13.2l-5.5 3.2v4.5M12 3.3l5.5 3.2v4.6M12 3.3 6.5 6.5v4.6M6.5 6.5l5.5 3.2 5.5-3.2M12 9.7v1.5',
    // Unit forms (UNIT-01).
    count: 'M9.5 4 7.5 20M16.5 4l-2 16M4.5 9h15M4 15h15',
    length: 'M3.5 7v10M20.5 7v10M6.5 12h11M9 9.5 6.5 12 9 14.5M15 9.5l2.5 2.5-2.5 2.5',
    area: 'M4.5 4.5h15v15h-15zM4.5 11.5l7-7M4.5 18.5l14-14M11.5 19.5l8-8',
    liquid: 'M12 3.5c-3.2 4.3-6 7.7-6 11a6 6 0 0 0 12 0c0-3.3-2.8-6.7-6-11zM9.2 15.2a2.9 2.9 0 0 0 2.8 2.6',
    // Raw material shapes (§30).
    block: 'M12 4 19.5 8.3v7.4L12 20l-7.5-4.3V8.3zM4.5 8.3l7.5 4.3 7.5-4.3M12 12.6V20',
    plate: 'M12 6.5 21 11.2v2.6l-9 4.7-9-4.7v-2.6zM3 11.2l9 4.7 9-4.7M12 15.9v2.6',
    sheet: 'M12 7 21 11.8 12 16.6 3 11.8z',
    round: 'M6 6h12M6 18h12M6 6a3 6 0 1 0 0 12a3 6 0 1 0 0-12M18 6a3 6 0 0 1 0 12',
    tube: 'M6 6h12M6 18h12M6 6a3 6 0 1 0 0 12a3 6 0 1 0 0-12M18 6a3 6 0 0 1 0 12M6 9.2a1.4 2.8 0 1 0 0 5.6a1.4 2.8 0 1 0 0-5.6',
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 20, weight = 1.75 }: { name: string; size?: number; weight?: number } = $props();
</script>

<svg class="icon icon-{name}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" fill="none" stroke="currentColor" stroke-width={weight} stroke-linecap="round" stroke-linejoin="round">
  <path d={paths[name]} />
</svg>
