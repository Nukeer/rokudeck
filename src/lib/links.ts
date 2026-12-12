// Pure helpers for turning pasted links into Roku deep-link parameters.
// Kept free of imports so it can run under `node --test` (type stripping) as well as in Vite.

/** Roku channel (app) id of YouTube. */
export const YOUTUBE_APP_ID = "837";

const VIDEO_ID = /^[A-Za-z0-9_-]{11}$/;
const YOUTUBE_HOSTS = new Set(["youtube.com", "youtube-nocookie.com"]);
const PATH_PREFIXES = new Set(["shorts", "live", "embed", "v", "e"]);

function cleanId(candidate: string | null | undefined): string | null {
  if (!candidate) return null;
  const id = candidate.trim();
  return VIDEO_ID.test(id) ? id : null;
}

/**
 * Extracts the 11-character YouTube video id from a URL (or a bare id).
 * Supports youtube.com/watch?v=, youtu.be/, /shorts/, /live/, /embed/, /v/, m./music./www. hosts,
 * youtube-nocookie.com and URLs without a scheme. Returns null when nothing valid is found.
 */
export function parseYouTubeId(input: string): string | null {
  const text = input.trim();
  if (!text) return null;
  const bare = cleanId(text);
  if (bare) return bare;

  let url: URL;
  try {
    url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? text : `https://${text}`);
  } catch {
    return null;
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") return null;

  const host = url.hostname.toLowerCase().replace(/^(www|m|music)\./, "");
  const segments = url.pathname.split("/").filter(Boolean);

  if (host === "youtu.be") return cleanId(segments[0]);
  if (!YOUTUBE_HOSTS.has(host)) return null;

  if (segments[0] === "watch") return cleanId(url.searchParams.get("v"));
  if (segments.length >= 2 && PATH_PREFIXES.has(segments[0])) return cleanId(segments[1]);
  // e.g. youtube.com/?v=ID or attribution_link?...&v=ID
  return cleanId(url.searchParams.get("v"));
}

export const MEDIA_TYPES = [
  { value: "movie", label: "Filme" },
  { value: "episode", label: "Episódio" },
  { value: "season", label: "Temporada" },
  { value: "series", label: "Série" },
  { value: "shortFormVideo", label: "Vídeo curto" },
  { value: "tvSpecial", label: "Especial de TV" },
  { value: "live", label: "Ao vivo" },
  { value: "special", label: "Especial" },
] as const;
