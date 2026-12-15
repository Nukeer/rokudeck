// Checks every relative link and image in the repository's Markdown files: the target must exist
// and, for links to a heading (`file.md#heading` or `#heading`), the anchor must match a heading
// slugged the way GitHub does it. External links (http, https, mailto) are not fetched.
// Usage: node scripts/check-links.mjs   (exit code 1 when something is broken)
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const root = resolve(dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, "$1")), "..");
const SKIP_DIRS = new Set([".git", "node_modules", "target", "dist", ".claude", "artifacts"]);

function markdownFiles(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...markdownFiles(full));
    else if (name.endsWith(".md")) out.push(full);
  }
  return out;
}

/** Text outside fenced code blocks and inline code. */
function stripCode(text) {
  return text.replace(/^(```|~~~)[\s\S]*?^\1/gm, "").replace(/`[^`\n]*`/g, "");
}

/** GitHub heading anchors (lowercase, punctuation removed, spaces to "-", "-N" for repeats). */
function anchors(file) {
  const seen = new Map();
  const set = new Set();
  for (const line of stripCode(readFileSync(file, "utf8")).split(/\r?\n/)) {
    const m = /^#{1,6}\s+(.+?)\s*#*\s*$/.exec(line);
    if (!m) continue;
    const text = m[1].replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/<[^>]+>/g, "");
    const base = text.toLowerCase().replace(/[^\p{L}\p{N}\p{M} _-]/gu, "").replace(/ /g, "-");
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    set.add(n === 0 ? base : `${base}-${n}`);
  }
  return set;
}

const anchorCache = new Map();
const anchorsOf = (file) => {
  if (!anchorCache.has(file)) anchorCache.set(file, anchors(file));
  return anchorCache.get(file);
};

let checked = 0;
const broken = [];
for (const file of markdownFiles(root)) {
  const text = stripCode(readFileSync(file, "utf8"));
  const targets = [
    ...[...text.matchAll(/!?\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g)].map((m) => m[1]),
    ...[...text.matchAll(/<(?:img|a)\s[^>]*?(?:src|href)="([^"]+)"/g)].map((m) => m[1]),
  ];
  for (const target of targets) {
    if (/^(https?:|mailto:)/i.test(target)) continue;
    checked++;
    const [pathPart, anchor] = target.split("#");
    const dest = pathPart ? resolve(dirname(file), decodeURI(pathPart)) : file;
    const where = `${relative(root, file)} → ${target}`;
    if (!existsSync(dest)) {
      broken.push(`${where} (missing file)`);
    } else if (anchor && dest.endsWith(".md") && !anchorsOf(dest).has(decodeURIComponent(anchor).toLowerCase())) {
      broken.push(`${where} (missing heading)`);
    }
  }
}

if (broken.length) {
  console.error(`${broken.length} broken link(s) out of ${checked}:\n  ${broken.join("\n  ")}`);
  process.exit(1);
}
console.log(`OK: ${checked} relative links checked.`);
