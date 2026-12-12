/** Formats milliseconds as h:mm:ss (>= 1 hour) or m:ss. */
export function formatTime(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms) || ms < 0) return "--:--";
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

export type PlayState = "play" | "pause" | "buffer" | "stop" | "other";

export function normalizeState(state: string | null | undefined): PlayState {
  switch ((state ?? "").toLowerCase()) {
    case "play":
      return "play";
    case "pause":
      return "pause";
    case "buffer":
    case "startup":
    case "open":
      return "buffer";
    case "stop":
    case "close":
    case "none":
    case "":
      return "stop";
    default:
      return "other";
  }
}

export function stateLabel(state: string | null | undefined): string {
  switch (normalizeState(state)) {
    case "play":
      return "Reproduzindo";
    case "pause":
      return "Pausado";
    case "buffer":
      return "Carregando";
    case "stop":
      return "Parado";
    default:
      return state ?? "Desconhecido";
  }
}

export function stateSymbol(state: string | null | undefined): string {
  switch (normalizeState(state)) {
    case "play":
      return "▶";
    case "pause":
      return "⏸";
    case "buffer":
      return "…";
    default:
      return "■";
  }
}

export function powerLabel(mode: string | null | undefined): string {
  switch (mode) {
    case "PowerOn":
      return "Ligada";
    case "DisplayOff":
      return "Tela desligada";
    case "Headless":
      return "Sem tela";
    case "Ready":
    case "Standby":
      return "Em espera";
    case null:
    case undefined:
    case "":
      return "Desconhecido";
    default:
      return mode;
  }
}

export function truncate(text: string, max: number): string {
  return text.length <= max ? text : text.slice(0, max - 1) + "…";
}
