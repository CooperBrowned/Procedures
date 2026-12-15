<script lang="ts" module>
  // A small, consistent icon set (24px grid, 1.25px strokes), so lists and buttons don't depend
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
    // A class and its instances: a procedure is a checklist and a run is one being played; a part
    // is a stepped machined block and stock three blocks stacked.
    procedures: 'M7 3.5h10a2 2 0 0 1 2 2v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM8.3 9.3l1.4 1.4 2.6-2.6M14 9.5h2M8.3 15.3l1.4 1.4 2.6-2.6M14 15.5h2',
    runs: 'M7 3.5h10a2 2 0 0 1 2 2V10M10.5 20.5H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2M8.3 8.3l1.4 1.4 2.6-2.6M14 8.5h2M8.3 13.3l1.4 1.4 2.6-2.6M14.5 14v7l6-3.5z',
    parts: 'M12 2.25L20.44 7.12L16.22 9.56L7.78 4.69ZM7.78 4.69L7.78 9.56L16.22 14.44L16.22 9.56M7.78 9.56L3.56 12L12 16.88L16.22 14.44M3.56 12L3.56 16.88L12 21.75L12 16.88M20.44 7.12L20.44 16.88L12 21.75',
    stock: 'M9.4 12.75L4.21 9.75M4.21 9.75L6.81 8.25M9.4 12.75L9.4 18.75M9.4 18.75L4.21 15.75M4.21 15.75L4.21 9.75M17.19 11.25L19.79 12.75M19.79 12.75L14.6 15.75M14.6 15.75L9.4 12.75M14.6 15.75L14.6 21.75M14.6 21.75L9.4 18.75M14.6 21.75L19.79 18.75M19.79 18.75L19.79 12.75M12 2.25L17.2 5.25M17.2 5.25L12 8.25M12 8.25L6.8 5.25M6.8 5.25L12 2.25M12 8.25L12 14.25M12 14.25L6.8 11.25M6.8 11.25L6.8 5.25M12 14.25L17.2 11.25M17.2 11.25L17.2 5.25',
    // Unit forms (UNIT-01).
    count: 'M9.5 4 7.5 20M16.5 4l-2 16M4.5 9h15M4 15h15',
    length: 'M3.5 7v10M20.5 7v10M6.5 12h11M9 9.5 6.5 12 9 14.5M15 9.5l2.5 2.5-2.5 2.5',
    area: 'M4.5 4.5h15v15h-15zM4.5 11.5l7-7M4.5 18.5l14-14M11.5 19.5l8-8',
    liquid: 'M12 3.5c-3.2 4.3-6 7.7-6 11a6 6 0 0 0 12 0c0-3.3-2.8-6.7-6-11zM9.2 15.2a2.9 2.9 0 0 0 2.8 2.6',
    // RAW-17: a filament reel, face on: its three hub slots and centre hole, and a strand run off it.
    filament: 'M2.75 11.5a8.25 8.25 0 1 0 16.5 0a8.25 8.25 0 1 0 -16.5 0zM9.6 11.5a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0 -2.8 0zM8.23 6.06A6.1 6.1 0 0 1 13.77 6.06A1.5 1.5 0 0 1 12.41 8.74A3.1 3.1 0 0 0 9.59 8.74A1.5 1.5 0 0 1 8.23 6.06M17.09 11.82A6.1 6.1 0 0 1 14.32 16.62A1.5 1.5 0 0 1 12.69 14.1A3.1 3.1 0 0 0 14.1 11.66A1.5 1.5 0 0 1 17.09 11.82M7.68 16.62A6.1 6.1 0 0 1 4.91 11.82A1.5 1.5 0 0 1 7.9 11.66A3.1 3.1 0 0 0 9.31 14.1A1.5 1.5 0 0 1 7.68 16.62M19.25 11.5V21',
    // Raw material shapes (§30).
    block: 'M12 2.75 20.25 7.5v9L12 21.25 3.75 16.5v-9zM3.75 7.5 12 12.25l8.25-4.75M12 12.25v9',
    plate: 'M12 5 21.5 10.25v3.5L12 19 2.5 13.75v-3.5zM2.5 10.25 12 15.5l9.5-5.25M12 15.5V19',
    sheet: 'M12 7 21 11.8 12 16.6 3 11.8z',
    round: 'M5.9 10.22A4.6 3.7 60 1 0 10.5 18.18A4.6 3.7 60 1 0 5.9 10.22M5.9 10.22L14.21 5.42A4.6 3.7 60 0 1 18.81 13.38L10.5 18.18',
    tube: 'M5.9 10.22A4.6 3.7 60 1 0 10.5 18.18A4.6 3.7 60 1 0 5.9 10.22M5.9 10.22L14.21 5.42A4.6 3.7 60 0 1 18.81 13.38L10.5 18.18M7.17 12.42A2.05 1.65 60 1 0 9.22 15.98A2.05 1.65 60 1 0 7.17 12.42',
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 20, weight = 1.25 }: { name: string; size?: number; weight?: number } = $props();
</script>

<svg class="icon icon-{name}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" fill="none" stroke="currentColor" stroke-width={weight} stroke-linecap="round" stroke-linejoin="round">
  <path d={paths[name]} />
</svg>
