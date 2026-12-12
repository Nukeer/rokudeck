// Self-check for links.ts. Run with: node --test src/lib/links.test.mjs (Node >= 22.18 strips TS types).
import { test } from "node:test";
import assert from "node:assert/strict";
import { parseYouTubeId } from "./links.ts";

const ID = "dQw4w9WgXcQ";

test("accepts the supported YouTube URL shapes", () => {
  const ok = [
    ID,
    `https://www.youtube.com/watch?v=${ID}`,
    `https://youtube.com/watch?v=${ID}&t=42s`,
    `https://www.youtube.com/watch?feature=share&v=${ID}&list=PL123&index=2`,
    `http://m.youtube.com/watch?v=${ID}`,
    `https://music.youtube.com/watch?v=${ID}&si=abc`,
    `youtube.com/watch?v=${ID}`,
    `www.youtube.com/watch?v=${ID}#t=1m`,
    `https://youtu.be/${ID}`,
    `https://youtu.be/${ID}?t=120&si=xyz`,
    `youtu.be/${ID}`,
    `https://www.youtube.com/shorts/${ID}`,
    `https://youtube.com/shorts/${ID}?feature=share`,
    `https://www.youtube.com/live/${ID}?si=abc`,
    `https://www.youtube.com/embed/${ID}?start=10`,
    `https://www.youtube-nocookie.com/embed/${ID}`,
    `  https://www.youtube.com/watch?v=${ID}  `,
  ];
  for (const link of ok) assert.equal(parseYouTubeId(link), ID, link);
});

test("rejects invalid input", () => {
  const bad = [
    "",
    "   ",
    "hello world",
    "https://vimeo.com/123456789",
    `https://example.com/watch?v=${ID}`,
    `https://notyoutube.com/watch?v=${ID}`,
    "https://www.youtube.com/watch?v=short",
    "https://www.youtube.com/watch?v=waytoolongvideoid",
    "https://www.youtube.com/channel/UC1234567890",
    "https://youtu.be/",
    `javascript:alert('${ID}')`,
  ];
  for (const link of bad) assert.equal(parseYouTubeId(link), null, link);
});
