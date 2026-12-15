#!/usr/bin/env node
// [theme] WCAG contrast of the design tokens in src/app.css, for both themes (#18/#17).
// Usage: node scripts/check-contrast.mjs   (exit code 1 if a required pair fails)
// Resolves var(--color-*) from Tailwind's theme.css, converts oklch/hex to sRGB and prints the
// ratio of each text/UI pair against the surfaces it is used on.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const css = readFileSync(root + "src/app.css", "utf8");
const tw = readFileSync(root + "node_modules/tailwindcss/theme.css", "utf8");

const vars = (text) => Object.fromEntries([...text.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
const twVars = vars(tw);
const block = (selector) => {
  const i = css.indexOf(selector);
  return vars(css.slice(i, css.indexOf("}", i)));
};
const themes = { dark: block(':root[data-theme="dark"]'), light: block(':root[data-theme="light"]') };

function parseColor(value, scope) {
  const v = value.match(/^var\(--([\w-]+)\)$/);
  if (v) return parseColor(scope[v[1]] ?? twVars[v[1]], scope);
  if (value.startsWith("#")) {
    const h = value.length === 4 ? [...value.slice(1)].map((c) => c + c).join("") : value.slice(1);
    return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
  }
  const o = value.match(/^oklch\(([\d.]+)(%?)\s+([\d.]+)\s+([\d.]+|none)\)$/);
  if (!o) throw new Error(`unsupported color: ${value}`);
  const L = Number(o[1]) / (o[2] ? 100 : 1);
  const C = Number(o[3]);
  const H = ((o[4] === "none" ? 0 : Number(o[4])) * Math.PI) / 180;
  const a = C * Math.cos(H);
  const b = C * Math.sin(H);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const lin = [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  return lin.map((c) => {
    c = Math.min(1, Math.max(0, c));
    return c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055;
  });
}

const luminance = (rgb) => {
  const [r, g, b] = rgb.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (x, y) => {
  const [a, b] = [luminance(x), luminance(y)].sort((p, q) => q - p);
  return (a + 0.05) / (b + 0.05);
};

// [foreground, background, minimum] — 4.5 for text, 3 for UI parts (borders, focus ring, icons),
// 0 for decorative/disabled pairs (reported only).
const TEXT = 4.5;
const UI = 3;
const pairs = [
  ...["fg-strong", "fg", "fg-soft", "fg-secondary", "fg-muted", "fg-subtle"].flatMap((fg) =>
    ["surface-0", "surface-1", "surface-2"].map((bg) => [fg, bg, TEXT]),
  ),
  ["fg-faint", "surface-1", 0],
  ["on-accent", "accent-strong", TEXT],
  ["on-accent", "accent", 0],
  ["on-accent", "danger-strong", TEXT],
  ...["accent-fg", "accent-fg-strong", "danger-fg", "danger-fg-strong", "danger-fg-muted", "warn-fg", "warn-fg-strong", "warn-fg-muted", "success-fg", "success-fg-strong", "info-fg", "info-fg-strong", "info-fg-stronger"].flatMap(
    (fg) => ["surface-0", "surface-1"].map((bg) => [fg, bg, TEXT]),
  ),
  ["danger-fg-strongest", "danger-deep", TEXT],
  ["accent-icon", "surface-1", UI],
  ["focus", "surface-0", UI],
  ["focus", "surface-1", UI],
  ["focus", "surface-2", UI],
  ["accent", "surface-1", UI],
  ["line-strong", "surface-0", 0],
  ["line-strong", "surface-1", 0],
  ["line", "surface-1", 0],
];

let failed = 0;
for (const [name, scope] of Object.entries(themes)) {
  console.log(`\n${name}`);
  for (const [fg, bg, min] of pairs) {
    const r = ratio(parseColor(`var(--${fg})`, scope), parseColor(`var(--${bg})`, scope));
    const ok = min === 0 || r >= min;
    // The dark theme keeps the original look (#18): its failures are reported, not enforced.
    if (!ok && name === "light") failed++;
    const tag = min === 0 ? "info" : ok ? "ok" : name === "light" ? "FAIL" : "below";
    console.log(`  ${fg.padEnd(20)} on ${bg.padEnd(14)} ${r.toFixed(2).padStart(5)}:1  ${min ? `(>= ${min})` : ""} ${tag}`);
  }
}
process.exit(failed ? 1 : 0);
