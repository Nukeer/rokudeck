// Runes-based i18n: `t("namespace.key", { param })` reads the reactive current language, so
// templates re-render when it changes (no restart). The language itself is driven by
// `settings.svelte.ts` (settings.language, or the system language when "auto").
import { en } from "./en";
import { ptBR, type Dict } from "./pt-BR";

export type Lang = "pt-BR" | "en";
export const LANGS: readonly Lang[] = ["pt-BR", "en"];

/** Native names, shown as-is in every language. */
export const LANGUAGE_NAMES: Record<Lang, string> = {
  "pt-BR": "Português (Brasil)",
  en: "English",
};

const dicts: Record<Lang, Dict> = { "pt-BR": ptBR, en };

/** Dotted paths to every string in the dictionary, e.g. "common.close". */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];

export type TKey = Leaves<Dict>;
/** Base keys that have `_one` / `_other` variants, for `tn()`. */
export type PluralKey = TKey extends infer K ? (K extends `${infer B}_other` ? B : never) : never;
export type Params = Record<string, string | number>;

/** Any variant of Portuguese → "pt-BR"; everything else → "en" (same rule as the backend). */
export function normalizeLang(code: string | null | undefined): Lang {
  const c = (code ?? "").trim().toLowerCase();
  return c === "pt" || c.startsWith("pt-") || c.startsWith("pt_") ? "pt-BR" : "en";
}

class I18n {
  /** Effective language (never "auto"). Starts from the browser language to avoid a flash. */
  lang = $state<Lang>(normalizeLang(typeof navigator !== "undefined" ? navigator.language : "pt-BR"));
}

export const i18n = new I18n();

/** Changes the UI language live and updates `<html lang>`. */
export function setLanguage(lang: Lang) {
  i18n.lang = lang;
  if (typeof document !== "undefined") document.documentElement.lang = lang;
}

function lookup(dict: Dict, key: string): string | undefined {
  let node: unknown = dict;
  for (const part of key.split(".")) {
    if (node == null || typeof node !== "object") return undefined;
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string" ? node : undefined;
}

function interpolate(text: string, params?: Params): string {
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in params ? String(params[name]) : m));
}

/** Translates `key` in the current language, replacing `{param}` placeholders. */
export function t(key: TKey, params?: Params): string {
  const text = lookup(dicts[i18n.lang], key) ?? lookup(ptBR, key) ?? key;
  return interpolate(text, params);
}

/** Plural: picks `<key>_one` when count is 1, otherwise `<key>_other`; `{count}` is filled in. */
export function tn(key: PluralKey, count: number, params?: Params): string {
  const suffix = count === 1 ? "_one" : "_other";
  return t(`${key}${suffix}` as TKey, { count, ...params });
}

/** BCP 47 locale for Intl / toLocale*() calls. */
export function locale(): string {
  return i18n.lang === "pt-BR" ? "pt-BR" : "en-US";
}
