<script lang="ts">
  // Minimal inline SVG icon set (stroke-based, 24x24 viewBox).
  const paths: Record<string, string> = {
    power: "M12 3v9 M6.3 6.3a8 8 0 1 0 11.4 0",
    eye: "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z", // [devices]
    eyeOff: "M3 3l18 18 M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.2 M6.6 6.6C3.8 8.4 2 12 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6 M9.9 9.9a3 3 0 0 0 4.2 4.2", // [devices]
    grip: "M9 5h.01 M15 5h.01 M9 12h.01 M15 12h.01 M9 19h.01 M15 19h.01", // [devices]
    timer: "M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16z M12 9v4l2.5 2 M9 2h6", // [sleepTimer]
    shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z M9 12l2 2 4-4", // [parental]
    calendar: "M4 6h16v14H4z M4 10h16 M8 3v4 M16 3v4 M8 14h.01 M12 14h.01 M16 14h.01", // [schedules]
    chart: "M4 4v16h16 M8 16v-4 M12 16V8 M16 16v-6", // [history]
    bell: "M6 8a6 6 0 1 1 12 0c0 7 3 9 3 9H3s3-2 3-9 M10.3 21a1.94 1.94 0 0 0 3.4 0", // [notifications]
    back: "M9 14 4 9l5-5 M4 9h11a5 5 0 0 1 0 10h-3",
    home: "M3 11 12 4l9 7 M5 10v10h5v-6h4v6h5V10",
    up: "m6 15 6-6 6 6",
    down: "m6 9 6 6 6-6",
    left: "m15 6-6 6 6 6",
    right: "m9 6 6 6-6 6",
    replay: "M3 12a9 9 0 1 0 3-6.7 M3 4v5h5",
    star: "M12 5v14 M5.9 8.5l12.2 7 M5.9 15.5l12.2-7",
    rev: "M11 18 3 12l8-6z M21 18l-8-6 8-6z",
    fwd: "M13 6l8 6-8 6z M3 6l8 6-8 6z",
    playpause: "M4 5l8 7-8 7z M15 5v14 M20 5v14",
    volDown: "M4 9v6h4l5 4V5L8 9z M17 12h4",
    volUp: "M4 9v6h4l5 4V5L8 9z M16 12h6 M19 9v6",
    mute: "M4 9v6h4l5 4V5L8 9z M16 9l5 6 M21 9l-5 6",
    search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M20 20l-4-4",
    find: "M8 3h8a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z M12 7v.01 M12 11v.01 M10 15h4",
    chUp: "M7 14l5-5 5 5",
    chDown: "M7 10l5 5 5-5",
    input: "M3 5h18v12H3z M8 21h8 M12 17v4",
    backspace: "M21 5H8l-6 7 6 7h13z M16 9l-5 6 M11 9l5 6",
    refresh: "M20 11a8 8 0 0 0-14.9-4 M4 4v4h4 M4 13a8 8 0 0 0 14.9 4 M20 20v-4h-4",
    tv: "M3 6h18v11H3z M8 21h8 M9 2l3 3 3-3",
    box: "M4 9h16v8H4z M7 13h.01 M17 13h-4",
    folder: "M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z", // [diagnostics]
    fileText: "M6 3h8l4 4v14H6z M14 3v4h4 M9 12h6 M9 16h6", // [diagnostics]
    keyboard: "M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10",
    help: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6 M12 17v.01",
    chevron: "m6 9 6 6 6-6",
    x: "M6 6l12 12 M18 6 6 18",
    send: "M4 12l16-8-6 16-3-7z",
    wifi: "M2 8.5a15 15 0 0 1 20 0 M5 12a10 10 0 0 1 14 0 M8.5 15.5a5 5 0 0 1 7 0 M12 19v.01",
    warn: "M12 3 2 20h20z M12 10v4 M12 17v.01",
    play: "M7 4l13 8-13 8z",
    grid: "M4 4h7v7H4z M13 4h7v7h-7z M4 13h7v7H4z M13 13h7v7h-7z",
    antenna: "M4 10h16v10H4z M8 3l4 4 4-4 M8 15h.01 M12 15h4",
    link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1 M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
    heart: "M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z",
    trash: "M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13",
    plus: "M12 5v14 M5 12h14",
    signal: "M4 20v-3 M9 20v-7 M14 20v-11 M19 20V4",
    gear: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
    bolt: "M13 2 4 14h7l-1 8 9-12h-7z", // [macros]
    record: "M12 6a6 6 0 1 0 0 12 6 6 0 0 0 0-12z", // [macros]
    pencil: "M4 20h4L19 9l-4-4L4 16z M14 6l4 4", // [macros]
    globe: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18z M3 12h18 M12 3a14 14 0 0 1 0 18 M12 3a14 14 0 0 0 0 18",
    sun: "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8z M12 2v2 M12 20v2 M4.9 4.9l1.4 1.4 M17.7 17.7l1.4 1.4 M2 12h2 M20 12h2 M4.9 19.1l1.4-1.4 M17.7 6.3l1.4-1.4", // [theme]
    moon: "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z", // [theme]
    monitor: "M3 4h18v12H3z M8 20h8 M12 16v4", // [theme]
  };

  let { name, class: klass = "size-5", strokeWidth = 2 }: { name: string; class?: string; strokeWidth?: number } =
    $props();
</script>

<svg
  class={klass}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={paths[name] ?? ""} />
</svg>
