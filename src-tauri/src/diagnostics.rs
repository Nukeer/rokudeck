//! Diagnóstico: log em arquivo, captura de panics, log de erros do frontend e
//! exportação dos logs num `.zip` para anexar a um relato de bug.
//!
//! - O log vai para `rokudeck.log` em `app_log_dir`
//!   (`%LOCALAPPDATA%\com.rokudeck.app\logs`), com rotação a cada ~2 MB e até
//!   [`KEEP_FILES`] arquivos. Em debug também vai para o stdout.
//! - Nível: Info; Debug em builds de debug ou com `diagnostics.verboseLogs`
//!   (aplicado em tempo real por [`on_settings_changed`]). Mensagens Debug de
//!   dependências são descartadas, para o arquivo não encher de ruído.
//! - Nunca registre segredos nem MACs completos: use [`mask_mac`].

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};
use zip::write::SimpleFileOptions;

use crate::i18n::{Msg, TrResult};
use crate::settings::SettingsState;

/// Nome do arquivo de log (sem extensão), em `app_log_dir`.
const LOG_FILE_NAME: &str = "rokudeck";
/// Tamanho máximo de cada arquivo de log antes de girar.
const MAX_LOG_BYTES: u128 = 2 * 1024 * 1024;
/// Arquivos de log mantidos (o atual + os girados).
const KEEP_FILES: usize = 5;
/// Alvo (`target`) das mensagens vindas da interface.
const FRONTEND_TARGET: &str = "frontend";
/// Tamanho máximo (em caracteres) de uma mensagem do frontend.
const FRONTEND_MAX_CHARS: usize = 2000;
/// Limite de mensagens do frontend por janela de tempo.
const FRONTEND_MAX_PER_WINDOW: usize = 20;
const FRONTEND_WINDOW: Duration = Duration::from_secs(60);

/// Configurações de diagnóstico (campo `diagnostics` de `settings.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiagnosticsSettings {
  /// Grava também mensagens de nível Debug.
  pub verbose_logs: bool,
}

/// Plugin de log, para registrar no `Builder` antes dos demais.
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
  // [e2e] com ROKUDECK_E2E_DATA_DIR, o log fica em <pasta>/logs (fora dos dados reais).
  let file_target = match crate::e2e::data_dir() {
    Some(dir) => TargetKind::Folder {
      path: dir.join("logs"),
      file_name: Some(LOG_FILE_NAME.into()),
    },
    None => TargetKind::LogDir {
      file_name: Some(LOG_FILE_NAME.into()),
    },
  };
  let mut targets = vec![Target::new(file_target)];
  if cfg!(debug_assertions) {
    targets.push(Target::new(TargetKind::Stdout));
  }
  tauri_plugin_log::Builder::new()
    .clear_targets()
    .targets(targets)
    .max_file_size(MAX_LOG_BYTES)
    .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
    .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
    // O filtro efetivo é `log::max_level` (ver `apply_level`); aqui só
    // descartamos o Debug das dependências.
    .level(log::LevelFilter::Debug)
    .filter(|m| m.level() <= log::Level::Info || is_own_target(m.target()))
    .build()
}

fn is_own_target(target: &str) -> bool {
  target.starts_with("rokudeck") || target == FRONTEND_TARGET
}

/// Nível efetivo para a configuração dada.
fn level_for(settings: &DiagnosticsSettings) -> log::LevelFilter {
  if settings.verbose_logs || cfg!(debug_assertions) {
    log::LevelFilter::Debug
  } else {
    log::LevelFilter::Info
  }
}

fn apply_level(settings: &DiagnosticsSettings) {
  log::set_max_level(level_for(settings));
}

/// Chamado no `setup`, depois de carregar as configurações: aplica o nível,
/// instala o hook de panic e registra a abertura do app.
pub fn init(app: &AppHandle) {
  let settings = app.state::<SettingsState>().get().diagnostics;
  apply_level(&settings);
  install_panic_hook();
  log::info!(
    "RokuDeck {} iniciado ({} {}, logs {})",
    app.package_info().version,
    std::env::consts::OS,
    std::env::consts::ARCH,
    if settings.verbose_logs {
      "detalhados"
    } else {
      "normais"
    }
  );
}

/// Reage a mudanças em `diagnostics` (nível do log em tempo real).
pub fn on_settings_changed(_app: &AppHandle, old: &DiagnosticsSettings, new: &DiagnosticsSettings) {
  if old != new {
    apply_level(new);
    log::info!("logs detalhados: {}", new.verbose_logs);
  }
}

/// Registra panics no log (mantendo o hook padrão, que escreve no stderr).
fn install_panic_hook() {
  let default_hook = std::panic::take_hook();
  std::panic::set_hook(Box::new(move |info| {
    let backtrace = std::backtrace::Backtrace::force_capture();
    log::error!("panic: {info}\n{backtrace}");
    log::logger().flush();
    default_hook(info);
  }));
}

/// Mascara um endereço MAC mantendo só o prefixo do fabricante (OUI):
/// `aa:bb:cc:dd:ee:ff` → `aa:bb:cc:**:**:**`. Formatos desconhecidos viram `**`.
pub fn mask_mac(mac: &str) -> String {
  let sep = if mac.contains('-') { '-' } else { ':' };
  let parts: Vec<&str> = mac.trim().split(sep).collect();
  let valid = parts.len() == 6
    && parts
      .iter()
      .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()));
  if !valid {
    return "**".into();
  }
  let s = sep.to_string();
  format!("{}{s}**{s}**{s}**", parts[..3].join(&s))
}

/// Mascara os MACs de um `known_devices.json` (campo `macs` de cada item).
pub fn mask_known_devices(json: &str) -> String {
  let Ok(mut value) = serde_json::from_str::<Value>(json) else {
    return "\"(arquivo inválido)\"".into();
  };
  if let Value::Array(items) = &mut value {
    for item in items {
      if let Some(Value::Array(macs)) = item.get_mut("macs") {
        for mac in macs {
          *mac = Value::String(mask_mac(mac.as_str().unwrap_or_default()));
        }
      }
    }
  }
  serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// Valor que substitui um segredo em `settings.json` exportado.
const SECRET_MASK: &str = "***";

/// Nome de chave que parece guardar um segredo (`token`, `password`, `secret`,
/// `apiKey`/`api_key`...), sem diferenciar maiúsculas.
fn is_secret_key(key: &str) -> bool {
  let k: String = key
    .chars()
    .filter(|c| *c != '_' && *c != '-')
    .flat_map(char::to_lowercase)
    .collect();
  ["token", "password", "secret", "apikey"]
    .iter()
    .any(|s| k.contains(s))
}

/// Troca o valor por `***`, preservando "vazio" (string vazia ou `null`) para
/// que o relato ainda mostre se o segredo estava definido.
fn mask_secret_value(value: &mut Value) {
  match value {
    Value::Null => {}
    Value::String(s) if s.is_empty() => {}
    _ => *value = Value::String(SECRET_MASK.into()),
  }
}

fn mask_secret_keys(value: &mut Value) {
  match value {
    Value::Object(map) => {
      for (key, v) in map.iter_mut() {
        if is_secret_key(key) {
          mask_secret_value(v);
        } else {
          mask_secret_keys(v);
        }
      }
    }
    Value::Array(items) => items.iter_mut().for_each(mask_secret_keys),
    _ => {}
  }
}

/// Mascara os segredos de um `settings.json` (ou de um patch dele) antes de
/// exportá-lo ou registrá-lo: `localApi.token`, `mqtt.password`,
/// `mqtt.username` e, por precaução, qualquer chave (em qualquer nível) cujo
/// nome contenha `token`, `password`, `secret` ou `apikey`. Valores vazios
/// continuam vazios. JSON inválido não é copiado (pode conter segredos).
pub fn mask_settings(json: &str) -> String {
  let Ok(mut value) = serde_json::from_str::<Value>(json) else {
    return "\"(settings.json inválido: omitido)\"".into();
  };
  mask_settings_value(&mut value);
  serde_json::to_string_pretty(&value).unwrap_or_default()
}

/// Versão de [`mask_settings`] sobre um [`Value`] já carregado.
pub fn mask_settings_value(value: &mut Value) {
  if let Some(token) = value.pointer_mut("/localApi/token") {
    mask_secret_value(token);
  }
  if let Some(mqtt) = value.get_mut("mqtt") {
    for key in ["password", "username"] {
      if let Some(v) = mqtt.get_mut(key) {
        mask_secret_value(v);
      }
    }
  }
  mask_secret_keys(value);
}

// ---------------------------------------------------------------------------
// Log do frontend
// ---------------------------------------------------------------------------

/// Janela deslizante para limitar o volume de mensagens do frontend.
#[derive(Default)]
pub struct FrontendLogLimiter(Mutex<FrontendLogState>);

#[derive(Default)]
struct FrontendLogState {
  recent: VecDeque<Instant>,
  dropped: usize,
}

impl FrontendLogLimiter {
  /// `Some(descartadas desde a última aceita)` se a mensagem pode ser gravada.
  fn admit(&self, now: Instant) -> Option<usize> {
    let mut s = self.0.lock().ok()?;
    while s
      .recent
      .front()
      .is_some_and(|t| now.duration_since(*t) >= FRONTEND_WINDOW)
    {
      s.recent.pop_front();
    }
    if s.recent.len() >= FRONTEND_MAX_PER_WINDOW {
      s.dropped += 1;
      return None;
    }
    s.recent.push_back(now);
    Some(std::mem::take(&mut s.dropped))
  }
}

/// Corta `text` em `max` caracteres (respeitando UTF-8).
fn truncate_chars(text: &str, max: usize) -> String {
  match text.char_indices().nth(max) {
    Some((i, _)) => format!("{}… [truncado]", &text[..i]),
    None => text.to_string(),
  }
}

fn parse_level(level: &str) -> log::Level {
  match level {
    "error" => log::Level::Error,
    "warn" => log::Level::Warn,
    "debug" => log::Level::Debug,
    _ => log::Level::Info,
  }
}

/// Grava no log uma mensagem da interface (erros não tratados, toasts de erro).
#[tauri::command]
pub fn log_frontend(limiter: State<'_, FrontendLogLimiter>, level: String, message: String) {
  let Some(dropped) = limiter.admit(Instant::now()) else {
    return;
  };
  if dropped > 0 {
    log::warn!(target: FRONTEND_TARGET, "{dropped} mensagem(ns) da interface descartada(s) (limite)");
  }
  let message = truncate_chars(&message, FRONTEND_MAX_CHARS);
  log::log!(target: FRONTEND_TARGET, parse_level(&level), "{message}");
}

// ---------------------------------------------------------------------------
// Abrir pasta / exportar
// ---------------------------------------------------------------------------

fn log_dir(app: &AppHandle) -> Result<PathBuf, Msg> {
  app
    .path()
    .app_log_dir()
    .map_err(|e| Msg::DiagnosticsLogDirUnavailable(e.to_string()))
}

/// Abre `path` no Explorer; com `select`, abre a pasta com o arquivo selecionado.
pub(crate) fn reveal(path: &Path, select: bool) -> Result<(), Msg> {
  let mut cmd = if cfg!(windows) {
    let mut c = std::process::Command::new("explorer");
    if select {
      c.arg("/select,");
    }
    c
  } else if cfg!(target_os = "macos") {
    let mut c = std::process::Command::new("open");
    if select {
      c.arg("-R");
    }
    c
  } else {
    std::process::Command::new("xdg-open")
  };
  let target = if select || cfg!(windows) || cfg!(target_os = "macos") {
    path
  } else {
    path.parent().unwrap_or(path)
  };
  cmd
    .arg(target)
    .spawn()
    .map(|_| ())
    .map_err(|e| Msg::DiagnosticsOpenFailed(e.to_string()))
}

/// Abre a pasta de logs no Explorer.
#[tauri::command]
pub fn open_log_folder(app: AppHandle, state: State<'_, SettingsState>) -> Result<(), String> {
  let lang = state.lang();
  let dir = log_dir(&app).tr_err(lang)?;
  std::fs::create_dir_all(&dir)
    .map_err(|e| Msg::DiagnosticsOpenFailed(e.to_string()))
    .tr_err(lang)?;
  reveal(&dir, false).tr_err(lang)
}

/// Nome do pacote exportado: `RokuDeck-logs-YYYYMMDD-HHMM.zip`.
pub fn export_file_name(now: chrono::NaiveDateTime) -> String {
  format!("RokuDeck-logs-{}.zip", now.format("%Y%m%d-%H%M"))
}

/// Caminho livre em `dir` para `name` (acrescenta `-2`, `-3`... se já existir).
fn unique_path(dir: &Path, name: &str) -> PathBuf {
  let first = dir.join(name);
  if !first.exists() {
    return first;
  }
  let stem = name.trim_end_matches(".zip");
  (2..)
    .map(|n| dir.join(format!("{stem}-{n}.zip")))
    .find(|p| !p.exists())
    .unwrap_or(first)
}

/// Arquivos de log em `dir` (`rokudeck.log` e os girados `rokudeck_<data>.log`).
fn log_files(dir: &Path) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(dir) else {
    return Vec::new();
  };
  let mut files: Vec<PathBuf> = entries
    .filter_map(|e| e.ok().map(|e| e.path()))
    .filter(|p| {
      p.is_file()
        && p.extension().is_some_and(|e| e == "log")
        && p
          .file_stem()
          .and_then(|s| s.to_str())
          .is_some_and(|s| s == LOG_FILE_NAME || s.starts_with(&format!("{LOG_FILE_NAME}_")))
    })
    .collect();
  files.sort();
  files
}

/// Monta o `.zip` em `out`: `logs/*.log`, `settings.json` (segredos
/// mascarados, ver [`mask_settings`]), `known_devices.json` (MACs mascarados) e `info.txt`. Retorna os nomes das
/// entradas, na ordem.
pub fn build_zip(
  out: &Path,
  log_dir: &Path,
  data_dir: &Path,
  info: &str,
) -> Result<Vec<String>, String> {
  let file = File::create(out).map_err(|e| e.to_string())?;
  let mut zip = zip::ZipWriter::new(file);
  let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
  let mut names = Vec::new();
  let mut add =
    |zip: &mut zip::ZipWriter<File>, name: String, bytes: &[u8]| -> Result<(), String> {
      zip
        .start_file(name.as_str(), options)
        .map_err(|e| e.to_string())?;
      zip.write_all(bytes).map_err(|e| e.to_string())?;
      names.push(name);
      Ok(())
    };

  add(&mut zip, "info.txt".into(), info.as_bytes())?;
  for path in log_files(log_dir) {
    // O arquivo atual está aberto pelo logger; ler é seguro (append-only).
    if let (Some(name), Ok(bytes)) = (path.file_name(), std::fs::read(&path)) {
      add(&mut zip, format!("logs/{}", name.to_string_lossy()), &bytes)?;
    }
  }
  if let Ok(text) = std::fs::read_to_string(data_dir.join("settings.json")) {
    add(
      &mut zip,
      "settings.json".into(),
      mask_settings(&text).as_bytes(),
    )?;
  }
  if let Ok(text) = std::fs::read_to_string(data_dir.join("known_devices.json")) {
    add(
      &mut zip,
      "known_devices.json".into(),
      mask_known_devices(&text).as_bytes(),
    )?;
  }
  zip.finish().map_err(|e| e.to_string())?;
  Ok(names)
}

fn info_text(app: &AppHandle, now: chrono::NaiveDateTime) -> String {
  format!(
    "RokuDeck {}\nOS: {} {}\nLocale: {}\nExported: {}\n",
    app.package_info().version,
    std::env::consts::OS,
    std::env::consts::ARCH,
    sys_locale::get_locale().unwrap_or_else(|| "?".into()),
    now.format("%Y-%m-%d %H:%M:%S"),
  )
}

/// Gera `RokuDeck-logs-YYYYMMDD-HHMM.zip` na pasta Downloads, mostra o
/// arquivo no Explorer e devolve o caminho.
#[tauri::command]
pub async fn export_logs(
  app: AppHandle,
  state: State<'_, SettingsState>,
) -> Result<String, String> {
  let lang = state.lang();
  let logs = log_dir(&app).tr_err(lang)?;
  let data = app
    .path()
    .app_data_dir()
    .map_err(|e| Msg::AppDataDirUnavailable(e.to_string()))
    .tr_err(lang)?;
  let downloads = app
    .path()
    .download_dir()
    .map_err(|_| Msg::DiagnosticsDownloadDirUnavailable)
    .tr_err(lang)?;
  let now = chrono::Local::now().naive_local();
  let out = unique_path(&downloads, &export_file_name(now));
  let info = info_text(&app, now);
  log::info!("exportando logs para {}", out.display());
  log::logger().flush();

  let target = out.clone();
  tauri::async_runtime::spawn_blocking(move || build_zip(&target, &logs, &data, &info))
    .await
    .map_err(|e| e.to_string())
    .and_then(|r| r)
    .map_err(|e| {
      log::warn!("falha ao exportar logs: {e}");
      let _ = std::fs::remove_file(&out);
      Msg::DiagnosticsExportFailed(e).tr(lang)
    })?;
  if let Err(e) = reveal(&out, true) {
    log::warn!("{}", e.tr(lang));
  }
  Ok(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::Read;

  fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .unwrap()
      .as_nanos();
    let dir = std::env::temp_dir().join(format!(
      "rokudeck-diag-{tag}-{}-{nanos}",
      std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  #[test]
  fn masks_mac_addresses() {
    assert_eq!(mask_mac("aa:bb:cc:dd:ee:ff"), "aa:bb:cc:**:**:**");
    assert_eq!(mask_mac("AA-BB-CC-01-02-03"), "AA-BB-CC-**-**-**");
    assert_eq!(mask_mac(" aa:bb:cc:dd:ee:ff "), "aa:bb:cc:**:**:**");
    assert_eq!(mask_mac("aa:bb:cc"), "**");
    assert_eq!(mask_mac("zz:bb:cc:dd:ee:ff"), "**");
    assert_eq!(mask_mac(""), "**");
  }

  #[test]
  fn masks_known_devices_json() {
    let json = r#"[{"serial":"X1","lastIp":"192.168.0.2","macs":["aa:bb:cc:dd:ee:ff","11:22:33:44:55:66"]},{"serial":"X2"}]"#;
    let masked = mask_known_devices(json);
    assert!(masked.contains("aa:bb:cc:**:**:**"));
    assert!(masked.contains("11:22:33:**:**:**"));
    assert!(!masked.contains("dd:ee:ff"));
    assert!(!masked.contains("44:55:66"));
    assert!(masked.contains("192.168.0.2"));
    assert!(!mask_known_devices("{oops").contains("oops"));
  }

  #[test]
  fn masks_settings_secrets() {
    let json = r#"{
      "language": "en",
      "localApi": { "enabled": true, "port": 8765, "token": "tok-abcdef" },
      "mqtt": { "host": "broker.lan", "username": "joao", "password": "hunter2" },
      "future": { "nested": [ { "clientSecret": "s3cr3t", "API_KEY": "k3y", "refreshToken": 42 } ] }
    }"#;
    let masked = mask_settings(json);
    for secret in ["tok-abcdef", "joao", "hunter2", "s3cr3t", "k3y", "42"] {
      assert!(!masked.contains(secret), "{secret} vazou: {masked}");
    }
    let v: Value = serde_json::from_str(&masked).unwrap();
    assert_eq!(v["localApi"]["token"], "***");
    assert_eq!(v["localApi"]["port"], 8765);
    assert_eq!(v["mqtt"]["password"], "***");
    assert_eq!(v["mqtt"]["username"], "***");
    assert_eq!(v["mqtt"]["host"], "broker.lan");
    assert_eq!(v["future"]["nested"][0]["clientSecret"], "***");
    assert_eq!(v["future"]["nested"][0]["API_KEY"], "***");
    assert_eq!(v["future"]["nested"][0]["refreshToken"], "***");
    assert_eq!(v["language"], "en");
  }

  #[test]
  fn masks_settings_keeps_empty_and_rejects_invalid() {
    let masked = mask_settings(
      r#"{"localApi":{"token":""},"mqtt":{"password":"","username":""},"x":{"secret":null}}"#,
    );
    let v: Value = serde_json::from_str(&masked).unwrap();
    assert_eq!(v["localApi"]["token"], "");
    assert_eq!(v["mqtt"]["password"], "");
    assert_eq!(v["mqtt"]["username"], "");
    assert!(v["x"]["secret"].is_null());

    let invalid = mask_settings(r#"{"mqtt":{"password":"hunter2""#);
    assert!(!invalid.contains("hunter2"));
    assert!(invalid.contains("omitido"));
  }

  #[test]
  fn export_file_name_format() {
    let dt = chrono::NaiveDate::from_ymd_opt(2026, 3, 7)
      .unwrap()
      .and_hms_opt(9, 5, 59)
      .unwrap();
    assert_eq!(export_file_name(dt), "RokuDeck-logs-20260307-0905.zip");
  }

  #[test]
  fn truncates_and_parses_frontend_messages() {
    assert_eq!(truncate_chars("abc", 5), "abc");
    let long = "é".repeat(2500);
    let cut = truncate_chars(&long, FRONTEND_MAX_CHARS);
    assert!(cut.starts_with(&"é".repeat(FRONTEND_MAX_CHARS)));
    assert!(cut.chars().count() < 2100);
    assert_eq!(parse_level("error"), log::Level::Error);
    assert_eq!(parse_level("whatever"), log::Level::Info);
  }

  #[test]
  fn frontend_limiter_drops_bursts() {
    let limiter = FrontendLogLimiter::default();
    let t0 = Instant::now();
    for _ in 0..FRONTEND_MAX_PER_WINDOW {
      assert_eq!(limiter.admit(t0), Some(0));
    }
    assert_eq!(limiter.admit(t0), None);
    assert_eq!(limiter.admit(t0), None);
    // Depois da janela, volta a aceitar e informa quantas foram descartadas.
    assert_eq!(limiter.admit(t0 + FRONTEND_WINDOW), Some(2));
  }

  #[test]
  fn verbose_setting_controls_level() {
    let verbose = DiagnosticsSettings { verbose_logs: true };
    assert_eq!(level_for(&verbose), log::LevelFilter::Debug);
    let expected = if cfg!(debug_assertions) {
      log::LevelFilter::Debug
    } else {
      log::LevelFilter::Info
    };
    assert_eq!(level_for(&DiagnosticsSettings::default()), expected);
  }

  #[test]
  fn builds_zip_with_logs_settings_and_masked_devices() {
    let root = temp_dir("zip");
    let logs = root.join("logs");
    let data = root.join("data");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(logs.join("rokudeck.log"), "linha atual").unwrap();
    std::fs::write(
      logs.join("rokudeck_2026-01-01_10-00-00.log"),
      "linha antiga",
    )
    .unwrap();
    std::fs::write(logs.join("outro.log"), "ignorar").unwrap();
    std::fs::write(logs.join("rokudeck.txt"), "ignorar").unwrap();
    std::fs::write(
      data.join("settings.json"),
      r#"{"language":"en","localApi":{"token":"PLANTED-TOKEN-0123456789abcdefghijklmnop"},"mqtt":{"username":"PLANTED-USER","password":"PLANTED-PASS"}}"#,
    )
    .unwrap();
    std::fs::write(
      data.join("known_devices.json"),
      r#"[{"serial":"X1","macs":["aa:bb:cc:dd:ee:ff"]}]"#,
    )
    .unwrap();

    let out = unique_path(&root, "RokuDeck-logs-20260101-1000.zip");
    assert_eq!(out, root.join("RokuDeck-logs-20260101-1000.zip"));
    let names = build_zip(&out, &logs, &data, "RokuDeck 0.1.0\n").unwrap();
    assert_eq!(
      names,
      [
        "info.txt",
        "logs/rokudeck.log",
        "logs/rokudeck_2026-01-01_10-00-00.log",
        "settings.json",
        "known_devices.json",
      ]
    );
    // Um segundo export no mesmo minuto não sobrescreve o primeiro.
    assert_eq!(
      unique_path(&root, "RokuDeck-logs-20260101-1000.zip"),
      root.join("RokuDeck-logs-20260101-1000-2.zip")
    );

    let mut archive = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
    let mut read = |name: &str| {
      let mut s = String::new();
      archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut s)
        .unwrap();
      s
    };
    assert_eq!(read("logs/rokudeck.log"), "linha atual");
    let settings = read("settings.json");
    assert!(settings.contains("\"language\": \"en\""));
    assert!(settings.contains("***"));
    assert!(!settings.contains("PLANTED"), "{settings}");
    let known = read("known_devices.json");
    assert!(known.contains("aa:bb:cc:**:**:**"));
    assert!(!known.contains("dd:ee:ff"));
    assert!(read("info.txt").starts_with("RokuDeck"));

    // Sem dados nem logs: só o info.txt.
    let empty = root.join("vazio");
    let names = build_zip(&root.join("b.zip"), &empty, &empty, "x").unwrap();
    assert_eq!(names, ["info.txt"]);

    std::fs::remove_dir_all(&root).unwrap();
  }
}
