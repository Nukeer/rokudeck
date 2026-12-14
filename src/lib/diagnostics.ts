// [diagnostics] Forwards frontend errors (uncaught errors, unhandled rejections, error toasts) to the
// backend log file (src-tauri/src/diagnostics.rs). The backend also rate-limits and truncates.
import { logFrontend, type FrontendLogLevel } from "./api";

/** Mirrors `DiagnosticsSettings` in src-tauri/src/diagnostics.rs. */
export interface DiagnosticsSettings {
  /** Also record debug-level messages. */
  verboseLogs: boolean;
}

const MAX_CHARS = 2000;
const MAX_PER_MINUTE = 30;
let windowStart = 0;
let sentInWindow = 0;

function describe(value: unknown): string {
  if (value instanceof Error) return value.stack || `${value.name}: ${value.message}`;
  if (typeof value === "string") return value;
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

/** Sends one message to the backend log. Never throws (a failing log must not cascade). */
export function reportFrontend(level: FrontendLogLevel, message: string) {
  const now = Date.now();
  if (now - windowStart > 60_000) {
    windowStart = now;
    sentInWindow = 0;
  }
  if (++sentInWindow > MAX_PER_MINUTE) return;
  try {
    void logFrontend(level, message.slice(0, MAX_CHARS)).catch(() => {});
  } catch {
    // ignore
  }
}

let installed = false;

/** Registers `error` / `unhandledrejection` listeners on window (idempotent). */
export function installErrorForwarding() {
  if (installed || typeof window === "undefined") return;
  installed = true;
  window.addEventListener("error", (e) => {
    const where = e.filename ? ` (${e.filename}:${e.lineno}:${e.colno})` : "";
    reportFrontend("error", `uncaught: ${e.error ? describe(e.error) : e.message}${where}`);
  });
  window.addEventListener("unhandledrejection", (e) => {
    reportFrontend("error", `unhandled rejection: ${describe(e.reason)}`);
  });
}
