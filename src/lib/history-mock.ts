// [history] Dev-only mock: ~60 days of plausible, deterministic usage for the mock devices
// (generated once per page load; "clear" works in memory until reload).
import type { UsageRow } from "./api";

const p2 = (n: number) => String(n).padStart(2, "0");
const dayKey = (d: Date) => `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())}`;
const addDays = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);

interface MockTv {
  serial: string;
  name: string;
  /** [appId, appName, weight, playing share] */
  apps: [string, string, number, number][];
  /** Average minutes on a weekday / weekend day. */
  weekday: number;
  weekend: number;
  /** Chance of a day with no use at all. */
  idle: number;
}

const TVS: MockTv[] = [
  {
    serial: "X00000AAAA01",
    name: "Sala",
    apps: [
      ["2285", "Globoplay", 5, 0.85],
      ["12", "Netflix", 4, 0.9],
      ["tvinput.dtv", "TV ao vivo", 4, 0.95],
      ["837", "YouTube", 3, 0.8],
      ["13", "Prime Video", 2, 0.88],
      ["61322", "Max", 1, 0.9],
    ],
    weekday: 170,
    weekend: 300,
    idle: 0.04,
  },
  {
    serial: "X00000BBBB02",
    name: "Quarto",
    apps: [
      ["12", "Netflix", 5, 0.9],
      ["837", "YouTube", 4, 0.75],
      ["291097", "Disney+", 2, 0.9],
      ["22297", "Spotify", 1, 0.6],
    ],
    weekday: 90,
    weekend: 160,
    idle: 0.12,
  },
  {
    serial: "X00000CCCC03",
    name: "Escritório",
    apps: [
      ["837", "YouTube", 3, 0.7],
      ["tvinput.hdmi1", "HDMI 1", 2, 0],
      ["22297", "Spotify", 2, 0.65],
    ],
    weekday: 45,
    weekend: 10,
    idle: 0.35,
  },
];

/** Small seeded PRNG (mulberry32) so the mock looks the same on every reload. */
function rng(seed: number) {
  return () => {
    seed |= 0;
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

function generate(days = 60): UsageRow[] {
  const rand = rng(11);
  const today = new Date();
  const rows: UsageRow[] = [];
  for (let i = days - 1; i >= 0; i--) {
    const date = addDays(today, -i);
    const day = dayKey(date);
    const weekend = date.getDay() === 0 || date.getDay() === 6;
    // Today is still in progress: about half of a normal day.
    const share = i === 0 ? 0.5 : 1;
    for (const tv of TVS) {
      if (rand() < tv.idle) continue;
      const minutes = (weekend ? tv.weekend : tv.weekday) * (0.45 + rand() * 1.1) * share;
      const weights = tv.apps.map(([, , w]) => w * (0.2 + rand() * 1.6));
      const sum = weights.reduce((a, b) => a + b, 0);
      tv.apps.forEach(([appId, appName, , playShare], k) => {
        const seconds = Math.round(((minutes * weights[k]) / sum) * 60);
        if (seconds < 120) return;
        const playingSeconds = Math.round(seconds * Math.min(1, playShare * (0.85 + rand() * 0.15)));
        rows.push({ day, serial: tv.serial, deviceName: tv.name, appId, appName, seconds, playingSeconds });
      });
    }
  }
  return rows;
}

let data: UsageRow[] | null = null;
const rows = () => (data ??= generate());

export function mockUsageHistory(from: string, to: string, serial: string | null): UsageRow[] {
  return rows()
    .filter((r) => r.day >= from && r.day <= to && (!serial || r.serial === serial))
    .map((r) => ({ ...r }));
}

export function mockClearUsageHistory(serial: string | null) {
  data = rows().filter((r) => serial && r.serial !== serial);
}

export function mockUsageCsvPath(): string {
  const d = new Date();
  const stamp = `${d.getFullYear()}${p2(d.getMonth() + 1)}${p2(d.getDate())}-${p2(d.getHours())}${p2(d.getMinutes())}`;
  return `C:\\Users\\demo\\Downloads\\RokuDeck-uso-${stamp}.csv`;
}
