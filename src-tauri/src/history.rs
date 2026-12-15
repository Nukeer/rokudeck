//! Histórico de uso: tempo por dia, TV e app (desligado por padrão).
//!
//! Quando ativado, uma tarefa consulta a cada [`TICK`] o app ativo de cada
//! dispositivo conhecido (pelo `last_ip`; quem não responde é ignorado em
//! silêncio) e soma, por (dia local, serial, app), o tempo em que um app — não
//! a tela inicial nem o protetor de tela — esteve aberto, e quanto desse tempo
//! o player estava reproduzindo (`/query/media-player` com `state="play"`).
//! TVs fora de `PowerOn` (tela apagada) não contam.
//!
//! Mesma ideia de acumulação do controle parental (`parental.rs`): o intervalo
//! entre duas consultas só conta se o mesmo app estava aberto nas duas e o
//! intervalo é plausível (no máximo 2× o período; mais que isso — TV fora do
//! ar, PC hibernou — não conta). Um intervalo que cruza a meia-noite é
//! dividido entre os dois dias.
//!
//! Os dados ficam só neste PC, em `usage_history.json` (gravado no máximo a
//! cada ~60 s e ao encerrar o app — ver [`flush`]); dias além de
//! `retentionDays` são apagados. Nada é enviado para a internet.

use std::collections::{BTreeMap, HashMap};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Local, NaiveDate, TimeDelta, TimeZone};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager, State};

use crate::ecp;
use crate::i18n::{Msg, TrResult};
use crate::known::KnownDevices;
use crate::settings::SettingsState;
use crate::storage;

const FILE_NAME: &str = "usage_history.json";
/// Período entre consultas.
pub const TICK_SECS: i64 = 20;
const TICK: Duration = Duration::from_secs(TICK_SECS as u64);
/// Intervalo máximo entre duas consultas para contar o tempo entre elas.
pub const MAX_GAP_SECS: i64 = 2 * TICK_SECS;
const SAVE_INTERVAL_SECS: i64 = 60;
pub const MIN_RETENTION_DAYS: u32 = 7;
pub const MAX_RETENTION_DAYS: u32 = 730;
/// Maior intervalo aceito numa consulta (evita respostas gigantes).
const MAX_QUERY_DAYS: i64 = 800;

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
  pub enabled: bool,
  /// Dias guardados (os mais antigos são apagados).
  pub retention_days: u32,
}

impl Default for HistorySettings {
  fn default() -> Self {
    Self {
      enabled: false,
      retention_days: 90,
    }
  }
}

impl HistorySettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if !(MIN_RETENTION_DAYS..=MAX_RETENTION_DAYS).contains(&self.retention_days) {
      return Err(Msg::HistoryInvalidRetention(
        MIN_RETENTION_DAYS,
        MAX_RETENTION_DAYS,
      ));
    }
    Ok(())
  }
}

// ---------------------------------------------------------------------------
// Dados e acumulação (funções puras, testáveis)
// ---------------------------------------------------------------------------

/// Uso de um app num dia, numa TV.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppUsage {
  /// Último nome visto.
  pub name: String,
  pub seconds: u64,
  pub playing_seconds: u64,
}

/// Conteúdo de `usage_history.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistoryFile {
  /// serial → último nome da TV (para TVs que saíram da lista de conhecidas).
  pub devices: BTreeMap<String, String>,
  /// dia ("AAAA-MM-DD") → serial → appId → uso.
  pub days: BTreeMap<String, BTreeMap<String, BTreeMap<String, AppUsage>>>,
}

impl HistoryFile {
  pub fn add(
    &mut self,
    day: &str,
    serial: &str,
    app_id: &str,
    name: &str,
    secs: u64,
    playing: u64,
  ) {
    let u = self
      .days
      .entry(day.to_string())
      .or_default()
      .entry(serial.to_string())
      .or_default()
      .entry(app_id.to_string())
      .or_default();
    if !name.is_empty() {
      u.name = name.to_string();
    }
    u.seconds = u.seconds.saturating_add(secs);
    u.playing_seconds = u.playing_seconds.saturating_add(playing).min(u.seconds);
  }

  /// Apaga os dias anteriores a `oldest_kept` ("AAAA-MM-DD" ordena como data).
  pub fn prune(&mut self, oldest_kept: &str) -> bool {
    let before = self.days.len();
    self.days.retain(|day, _| day.as_str() >= oldest_kept);
    self.days.len() != before
  }

  /// Apaga tudo, ou só uma TV.
  pub fn clear(&mut self, serial: Option<&str>) -> bool {
    match serial {
      None => {
        let changed = !self.days.is_empty() || !self.devices.is_empty();
        *self = Self::default();
        changed
      }
      Some(s) => {
        let mut changed = self.devices.remove(s).is_some();
        for d in self.days.values_mut() {
          changed |= d.remove(s).is_some();
        }
        self.days.retain(|_, d| !d.is_empty());
        changed
      }
    }
  }

  /// Linhas de `from..=to` (dias inclusivos), opcionalmente de uma TV.
  /// `names` tem precedência sobre os nomes gravados (nomes atuais das TVs).
  pub fn rows(
    &self,
    from: &str,
    to: &str,
    serial: Option<&str>,
    names: &HashMap<String, String>,
  ) -> Vec<UsageRow> {
    let mut out = Vec::new();
    for (day, devices) in self.days.range(from.to_string()..=to.to_string()) {
      for (s, apps) in devices {
        if serial.is_some_and(|x| x != s) {
          continue;
        }
        let device_name = names
          .get(s)
          .or_else(|| self.devices.get(s))
          .cloned()
          .unwrap_or_else(|| s.clone());
        for (app_id, u) in apps {
          if u.seconds == 0 {
            continue;
          }
          out.push(UsageRow {
            day: day.clone(),
            serial: s.clone(),
            device_name: device_name.clone(),
            app_id: app_id.clone(),
            app_name: if u.name.is_empty() {
              app_id.clone()
            } else {
              u.name.clone()
            },
            seconds: u.seconds,
            playing_seconds: u.playing_seconds,
          });
        }
      }
    }
    out
  }
}

/// Uma linha de `get_usage_history`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRow {
  pub day: String,
  pub serial: String,
  pub device_name: String,
  pub app_id: String,
  pub app_name: String,
  pub seconds: u64,
  pub playing_seconds: u64,
}

/// Leitura de uma TV numa consulta: o app aberto (não a tela inicial).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
  pub app_id: String,
  pub app_name: String,
  pub playing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Observation {
  app_id: String,
  at: i64,
  playing: bool,
}

/// "AAAA-MM-DD".
pub fn day_string(d: NaiveDate) -> String {
  d.format("%Y-%m-%d").to_string()
}

/// Divide `[start, end)` (unix s) pelos dias locais de `tz`.
pub fn split_by_day<Tz: TimeZone>(tz: &Tz, start: i64, end: i64) -> Vec<(String, u64)> {
  let mut out = Vec::new();
  let mut cur = start;
  while cur < end {
    let Some(dt) = tz.timestamp_opt(cur, 0).earliest() else {
      break;
    };
    let date = dt.date_naive();
    let next_midnight = date
      .succ_opt()
      .and_then(|d| d.and_hms_opt(0, 0, 0))
      .and_then(|d| tz.from_local_datetime(&d).earliest())
      .map(|d| d.timestamp())
      .filter(|t| *t > cur)
      .unwrap_or(end);
    let seg_end = next_midnight.min(end);
    out.push((day_string(date), (seg_end - cur) as u64));
    cur = seg_end;
  }
  out
}

/// Acumulador entre consultas.
#[derive(Debug, Default)]
pub struct Tracker {
  pub file: HistoryFile,
  last: HashMap<String, Observation>,
  dirty: bool,
  last_save: i64,
}

impl Tracker {
  pub fn new(file: HistoryFile, now: i64) -> Self {
    Self {
      file,
      last_save: now,
      ..Default::default()
    }
  }

  /// Registra a leitura de uma TV (`None` = tela inicial, protetor de tela,
  /// tela apagada ou sem resposta). Soma o intervalo desde a leitura anterior
  /// se o mesmo app continuava aberto e o intervalo é plausível; o tempo
  /// "reproduzindo" conta quando o player reproduzia nas duas leituras.
  pub fn observe<Tz: TimeZone>(
    &mut self,
    tz: &Tz,
    serial: &str,
    sample: Option<&Sample>,
    now: i64,
  ) -> bool {
    let Some(s) = sample.filter(|s| !s.app_id.is_empty()) else {
      self.last.remove(serial);
      return false;
    };
    let mut changed = false;
    if let Some(p) = self.last.get(serial)
      && p.app_id == s.app_id
    {
      let gap = now - p.at;
      if gap > 0 && gap <= MAX_GAP_SECS {
        let playing = p.playing && s.playing;
        for (day, secs) in split_by_day(tz, p.at, now) {
          let play = if playing { secs } else { 0 };
          self
            .file
            .add(&day, serial, &s.app_id, &s.app_name, secs, play);
        }
        changed = true;
      }
    }
    self.last.insert(
      serial.to_string(),
      Observation {
        app_id: s.app_id.clone(),
        at: now,
        playing: s.playing,
      },
    );
    self.dirty |= changed;
    changed
  }

  /// Lembra o nome atual de uma TV (gravado junto com o uso).
  pub fn remember_device(&mut self, serial: &str, name: &str) {
    if !name.is_empty() && self.file.devices.get(serial).map(String::as_str) != Some(name) {
      self
        .file
        .devices
        .insert(serial.to_string(), name.to_string());
      self.dirty = true;
    }
  }

  pub fn prune(&mut self, oldest_kept: &str) {
    if self.file.prune(oldest_kept) {
      self.dirty = true;
    }
  }

  pub fn should_save(&self, now: i64) -> bool {
    self.dirty && now - self.last_save >= SAVE_INTERVAL_SECS
  }

  /// Dados ainda não gravados (e os marca como gravados); `None` se não há
  /// nada pendente (idempotente).
  pub fn take_pending(&mut self, now: i64) -> Option<HistoryFile> {
    if !self.dirty {
      return None;
    }
    self.dirty = false;
    self.last_save = now;
    Some(self.file.clone())
  }

  pub fn forget_observations(&mut self) {
    self.last.clear();
  }
}

/// Primeiro dia mantido para `retention_days` (contando hoje).
pub fn oldest_kept(today: NaiveDate, retention_days: u32) -> String {
  let keep = i64::from(retention_days.max(1)) - 1;
  day_string(today - TimeDelta::days(keep))
}

/// Valida "AAAA-MM-DD".
pub fn parse_day(s: &str) -> Result<NaiveDate, Msg> {
  NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| Msg::HistoryInvalidDate(s.to_string()))
}

// ---------------------------------------------------------------------------
// CSV
// ---------------------------------------------------------------------------

/// Campo CSV (RFC 4180): entre aspas se tiver separador, aspas ou quebra de
/// linha. Texto que começa com `=`, `+`, `-`, `@`, tab ou CR ganha um `'` na
/// frente, para planilhas não o executarem como fórmula (nomes vêm da TV).
pub fn csv_field(s: &str) -> String {
  let guarded = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
    format!("'{s}")
  } else {
    s.to_string()
  };
  if guarded.contains([',', '"', '\n', '\r']) {
    format!("\"{}\"", guarded.replace('"', "\"\""))
  } else {
    guarded
  }
}

/// CSV completo (com BOM UTF-8 para o Excel reconhecer acentos; linhas CRLF).
pub fn to_csv(rows: &[UsageRow]) -> String {
  let mut out =
    String::from("\u{feff}date,device,serial,app_id,app_name,seconds,playing_seconds,minutes\r\n");
  for r in rows {
    let fields = [
      csv_field(&r.day),
      csv_field(&r.device_name),
      csv_field(&r.serial),
      csv_field(&r.app_id),
      csv_field(&r.app_name),
      r.seconds.to_string(),
      r.playing_seconds.to_string(),
      format!("{:.1}", r.seconds as f64 / 60.0),
    ];
    out.push_str(&fields.join(","));
    out.push_str("\r\n");
  }
  out
}

pub fn export_file_name(now: chrono::NaiveDateTime) -> String {
  format!("RokuDeck-uso-{}.csv", now.format("%Y%m%d-%H%M"))
}

/// Caminho livre em `dir` para `name` (acrescenta `-2`, `-3`... se já existir).
fn unique_path(dir: &Path, name: &str) -> PathBuf {
  let first = dir.join(name);
  if !first.exists() {
    return first;
  }
  let stem = name.trim_end_matches(".csv");
  (2..1000)
    .map(|n| dir.join(format!("{stem}-{n}.csv")))
    .find(|p| !p.exists())
    .unwrap_or(first)
}

// ---------------------------------------------------------------------------
// Estado e tarefa
// ---------------------------------------------------------------------------

/// Gerenciado pelo Tauri (registrado em [`init`]).
#[derive(Default)]
pub struct HistoryState {
  tracker: Mutex<Option<Tracker>>,
  task: Mutex<Option<JoinHandle<()>>>,
}

impl HistoryState {
  fn with<R>(&self, app: &AppHandle, f: impl FnOnce(&mut Tracker) -> R) -> Result<R, Msg> {
    let mut guard = self.tracker.lock().map_err(|_| Msg::HistoryUnavailable)?;
    let tracker = guard.get_or_insert_with(|| Tracker::new(load(app), Local::now().timestamp()));
    Ok(f(tracker))
  }
}

fn load(app: &AppHandle) -> HistoryFile {
  let Ok(path) = storage::data_file(app, FILE_NAME) else {
    return HistoryFile::default();
  };
  match std::fs::read_to_string(&path) {
    Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
      log::warn!("{FILE_NAME} inválido, ignorando: {e}");
      HistoryFile::default()
    }),
    Err(_) => HistoryFile::default(),
  }
}

fn save(app: &AppHandle, file: &HistoryFile) -> Result<(), Msg> {
  let path = storage::data_file(app, FILE_NAME)?;
  let json = serde_json::to_string(file).map_err(|e| Msg::HistorySaveFailed(e.to_string()))?;
  storage::write_atomic(&path, &json).map_err(|e| e.into_msg(Msg::HistorySaveFailed))
}

fn save_logged(app: &AppHandle, file: &HistoryFile) {
  if let Err(e) = save(app, file) {
    log::warn!("{}", e.tr(crate::i18n::Lang::PtBr));
  }
}

/// Leitura de uma TV: app aberto (sem tela inicial/protetor de tela), se a
/// tela está ligada (TVs) e se o player está reproduzindo.
async fn sample(ip: Ipv4Addr, is_tv: bool) -> Option<Sample> {
  let url = format!("http://{ip}:{}/query/active-app", ecp::ECP_PORT);
  let resp = ecp::client().get(url).send().await.ok()?;
  if !resp.status().is_success() {
    return None;
  }
  let xml = resp.text().await.ok()?;
  if screensaver_active(&xml) {
    return None;
  }
  let active = ecp::parse_active_app(&xml).ok()??;
  if active.id.is_empty() {
    return None;
  }
  let power = async {
    if is_tv {
      ecp::device_info(ip).await.ok().map(|d| d.power_mode)
    } else {
      None
    }
  };
  let (player, power) = futures::join!(ecp::media_player(ip), power);
  if power.is_some_and(|p| !p.is_empty() && p != "PowerOn") {
    return None;
  }
  let playing = player
    .ok()
    .flatten()
    .is_some_and(|p| p.state.eq_ignore_ascii_case("play"));
  Some(Sample {
    app_id: active.id,
    app_name: active.name,
    playing,
  })
}

/// `/query/active-app` traz `<screensaver>` enquanto o protetor de tela roda.
pub fn screensaver_active(xml: &str) -> bool {
  roxmltree::Document::parse(xml).is_ok_and(|doc| {
    doc
      .root_element()
      .children()
      .any(|n| n.has_tag_name("screensaver"))
  })
}

/// Uma consulta: lê todas as TVs conhecidas e soma o uso.
async fn tick(app: &AppHandle) {
  let cfg = app.state::<SettingsState>().get().history;
  if !cfg.enabled {
    return;
  }
  let targets: Vec<(String, String, Ipv4Addr, bool)> = app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .filter_map(|d| {
      let ip = ecp::validate_ip(&d.last_ip).ok()?;
      Some((d.serial, d.name, ip, d.is_tv))
    })
    .collect();
  let samples =
    futures::future::join_all(targets.iter().map(|(_, _, ip, is_tv)| sample(*ip, *is_tv))).await;

  let now = Local::now();
  let ts = now.timestamp();
  let oldest = oldest_kept(now.date_naive(), cfg.retention_days);
  let snapshot = app.state::<HistoryState>().with(app, |t| {
    t.prune(&oldest);
    for ((serial, name, _, _), s) in targets.iter().zip(&samples) {
      if t.observe(&Local, serial, s.as_ref(), ts) {
        t.remember_device(serial, name);
      }
    }
    if t.should_save(ts) {
      t.take_pending(ts)
    } else {
      None
    }
  });
  match snapshot {
    Ok(Some(file)) => save_logged(app, &file),
    Ok(None) => {}
    Err(e) => log::warn!("{}", e.tr(crate::i18n::Lang::PtBr)),
  }
}

fn start(app: &AppHandle) {
  let state = app.state::<HistoryState>();
  let Ok(mut task) = state.task.lock() else {
    return;
  };
  if task.is_some() {
    return;
  }
  let handle = app.clone();
  *task = Some(tauri::async_runtime::spawn(async move {
    let mut interval = tokio::time::interval(TICK);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
      interval.tick().await;
      tick(&handle).await;
    }
  }));
}

fn stop(app: &AppHandle) {
  let state = app.state::<HistoryState>();
  if let Some(task) = state.task.lock().ok().and_then(|mut t| t.take()) {
    task.abort();
  }
  // Grava o pendente e esquece as leituras (o tempo parado não conta).
  let snapshot = state.with(app, |t| {
    t.forget_observations();
    t.take_pending(Local::now().timestamp())
  });
  if let Ok(Some(file)) = snapshot {
    save_logged(app, &file);
  }
}

/// Grava na hora o uso pendente (ao encerrar o app). Rápido e idempotente;
/// se o histórico nunca foi carregado, não faz nada.
pub fn flush(app: &AppHandle) {
  let Some(state) = app.try_state::<HistoryState>() else {
    return;
  };
  let pending = state
    .tracker
    .lock()
    .ok()
    .and_then(|mut t| t.as_mut()?.take_pending(Local::now().timestamp()));
  if let Some(file) = pending {
    save_logged(app, &file);
  }
}

/// Registra o estado e inicia a tarefa se ativado (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(HistoryState::default());
  if app.state::<SettingsState>().get().history.enabled {
    start(app);
  }
}

pub fn on_settings_changed(app: &AppHandle, old: &HistorySettings, new: &HistorySettings) {
  if old.enabled != new.enabled {
    if new.enabled {
      start(app);
    } else {
      stop(app);
    }
  }
  if new.retention_days < old.retention_days {
    let oldest = oldest_kept(Local::now().date_naive(), new.retention_days);
    let snapshot = app.state::<HistoryState>().with(app, |t| {
      t.prune(&oldest);
      t.take_pending(Local::now().timestamp())
    });
    if let Ok(Some(file)) = snapshot {
      save_logged(app, &file);
    }
  }
}

fn device_names(app: &AppHandle) -> HashMap<String, String> {
  app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .map(|d| (d.serial, d.name))
    .collect()
}

/// Uso por dia/TV/app de `from` a `to` ("AAAA-MM-DD", inclusivos).
#[tauri::command]
pub fn get_usage_history(
  app: AppHandle,
  state: State<'_, HistoryState>,
  settings: State<'_, SettingsState>,
  from: String,
  to: String,
  serial: Option<String>,
) -> Result<Vec<UsageRow>, String> {
  let lang = settings.lang();
  let (f, t) = (parse_day(&from).tr_err(lang)?, parse_day(&to).tr_err(lang)?);
  if t < f || (t - f).num_days() > MAX_QUERY_DAYS {
    return Err(Msg::HistoryInvalidDate(format!("{from}..{to}")).tr(lang));
  }
  let names = device_names(&app);
  state
    .with(&app, |tr| {
      tr.file.rows(&from, &to, serial.as_deref(), &names)
    })
    .tr_err(lang)
}

/// Apaga o histórico (todo, ou de uma TV) e grava na hora.
#[tauri::command]
pub fn clear_usage_history(
  app: AppHandle,
  state: State<'_, HistoryState>,
  settings: State<'_, SettingsState>,
  serial: Option<String>,
) -> Result<(), String> {
  let lang = settings.lang();
  let snapshot = state
    .with(&app, |t| {
      t.file.clear(serial.as_deref());
      if let Some(s) = serial.as_deref() {
        t.last.remove(s);
      } else {
        t.forget_observations();
      }
      t.dirty = false;
      t.last_save = Local::now().timestamp();
      t.file.clone()
    })
    .tr_err(lang)?;
  save(&app, &snapshot).tr_err(lang)
}

/// Exporta todo o histórico como CSV em Downloads, mostra no Explorer e
/// devolve o caminho.
#[tauri::command]
pub fn export_usage_history_csv(
  app: AppHandle,
  state: State<'_, HistoryState>,
  settings: State<'_, SettingsState>,
) -> Result<String, String> {
  let lang = settings.lang();
  let names = device_names(&app);
  let rows = state
    .with(&app, |t| {
      t.file.rows("0000-00-00", "9999-99-99", None, &names)
    })
    .tr_err(lang)?;
  let downloads = app
    .path()
    .download_dir()
    .map_err(|_| Msg::DiagnosticsDownloadDirUnavailable)
    .tr_err(lang)?;
  let out = unique_path(&downloads, &export_file_name(Local::now().naive_local()));
  std::fs::write(&out, to_csv(&rows))
    .map_err(|e| Msg::HistoryExportFailed(e.to_string()))
    .tr_err(lang)?;
  log::info!("histórico de uso exportado para {}", out.display());
  if let Err(e) = crate::diagnostics::reveal(&out, true) {
    log::warn!("{}", e.tr(lang));
  }
  Ok(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::{Settings, apply_patch};
  use chrono::FixedOffset;
  use serde_json::json;

  /// UTC-3 (Brasília), sem horário de verão.
  fn brt() -> FixedOffset {
    FixedOffset::west_opt(3 * 3600).unwrap()
  }

  fn ts(y: i32, m: u32, d: u32, h: u32, min: u32, s: u32) -> i64 {
    brt()
      .with_ymd_and_hms(y, m, d, h, min, s)
      .unwrap()
      .timestamp()
  }

  fn app(id: &str, playing: bool) -> Sample {
    Sample {
      app_id: id.into(),
      app_name: format!("App {id}"),
      playing,
    }
  }

  fn secs(t: &Tracker, day: &str, serial: &str, app: &str) -> (u64, u64) {
    t.file
      .days
      .get(day)
      .and_then(|d| d.get(serial))
      .and_then(|s| s.get(app))
      .map(|u| (u.seconds, u.playing_seconds))
      .unwrap_or((0, 0))
  }

  #[test]
  fn settings_defaults_and_validation() {
    let s = HistorySettings::default();
    assert!(!s.enabled);
    assert_eq!(s.retention_days, 90);
    assert_eq!(Settings::default().history, s);
    let next = apply_patch(
      &Settings::default(),
      json!({ "history": { "enabled": true, "retentionDays": 30 } }),
    )
    .unwrap();
    assert!(next.history.enabled);
    assert_eq!(next.history.retention_days, 30);
    let v = serde_json::to_value(&next).unwrap();
    assert_eq!(v["history"]["retentionDays"], json!(30));
    assert!(
      apply_patch(
        &Settings::default(),
        json!({ "history": { "retentionDays": 3 } })
      )
      .is_err()
    );
    assert!(
      apply_patch(
        &Settings::default(),
        json!({ "history": { "retentionDays": 10000 } })
      )
      .is_err()
    );
  }

  #[test]
  fn counts_only_active_non_home_app() {
    let tz = brt();
    let mut t = Tracker::default();
    let t0 = ts(2026, 3, 10, 20, 0, 0);
    // Primeira leitura: nada a somar ainda.
    assert!(!t.observe(&tz, "S1", Some(&app("12", true)), t0));
    // Mesmo app 20 s depois: soma 20 s (reproduzindo nas duas leituras).
    assert!(t.observe(&tz, "S1", Some(&app("12", true)), t0 + 20));
    // Pausado: conta como aberto, não como reproduzindo.
    assert!(t.observe(&tz, "S1", Some(&app("12", false)), t0 + 40));
    assert_eq!(secs(&t, "2026-03-10", "S1", "12"), (40, 20));
    // Tela inicial (None ou id vazio) interrompe: o intervalo seguinte não conta.
    assert!(!t.observe(&tz, "S1", Some(&app("", false)), t0 + 60));
    assert!(!t.observe(&tz, "S1", Some(&app("12", true)), t0 + 80));
    assert!(!t.observe(&tz, "S1", None, t0 + 100));
    assert!(!t.observe(&tz, "S1", Some(&app("12", true)), t0 + 120));
    assert_eq!(secs(&t, "2026-03-10", "S1", "12"), (40, 20));
    // Troca de app: o intervalo da troca não conta para nenhum.
    assert!(!t.observe(&tz, "S1", Some(&app("837", false)), t0 + 140));
    assert!(t.observe(&tz, "S1", Some(&app("837", false)), t0 + 160));
    assert_eq!(secs(&t, "2026-03-10", "S1", "837"), (20, 0));
    // TVs são independentes.
    assert!(!t.observe(&tz, "S2", Some(&app("837", false)), t0 + 160));
    assert_eq!(secs(&t, "2026-03-10", "S2", "837"), (0, 0));
    assert_eq!(t.file.days["2026-03-10"]["S1"]["12"].name, "App 12");
  }

  #[test]
  fn gaps_longer_than_twice_the_interval_are_not_counted() {
    let tz = brt();
    let mut t = Tracker::default();
    let t0 = ts(2026, 3, 10, 20, 0, 0);
    t.observe(&tz, "S1", Some(&app("12", false)), t0);
    // Exatamente 2× o intervalo ainda conta.
    assert!(t.observe(&tz, "S1", Some(&app("12", false)), t0 + MAX_GAP_SECS));
    // Mais que isso (PC hibernou, TV fora do ar): não conta, mas recomeça daqui.
    let t1 = t0 + MAX_GAP_SECS;
    assert!(!t.observe(&tz, "S1", Some(&app("12", false)), t1 + MAX_GAP_SECS + 1));
    assert!(t.observe(&tz, "S1", Some(&app("12", false)), t1 + MAX_GAP_SECS + 21));
    assert_eq!(
      secs(&t, "2026-03-10", "S1", "12"),
      (MAX_GAP_SECS as u64 + 20, 0)
    );
    // Relógio voltando para trás também não conta.
    assert!(!t.observe(&tz, "S1", Some(&app("12", false)), t0));
  }

  #[test]
  fn day_rollover_splits_the_interval() {
    let tz = brt();
    let mut t = Tracker::default();
    let before = ts(2026, 3, 10, 23, 59, 50);
    t.observe(&tz, "S1", Some(&app("12", true)), before);
    assert!(t.observe(&tz, "S1", Some(&app("12", true)), before + 30));
    assert_eq!(secs(&t, "2026-03-10", "S1", "12"), (10, 10));
    assert_eq!(secs(&t, "2026-03-11", "S1", "12"), (20, 20));
    // Virada de mês/ano também.
    assert_eq!(
      split_by_day(&tz, ts(2026, 12, 31, 23, 59, 59), ts(2027, 1, 1, 0, 0, 4)),
      vec![("2026-12-31".to_string(), 1), ("2027-01-01".to_string(), 4)]
    );
    assert!(split_by_day(&tz, 10, 10).is_empty());
  }

  #[test]
  fn pruning_and_clearing() {
    let mut f = HistoryFile::default();
    for day in ["2026-01-01", "2026-03-01", "2026-03-30", "2026-03-31"] {
      f.add(day, "S1", "12", "Netflix", 60, 30);
    }
    f.add("2026-03-31", "S2", "837", "YouTube", 60, 0);
    f.devices.insert("S1".into(), "Sala".into());
    f.devices.insert("S2".into(), "Quarto".into());
    let today = NaiveDate::from_ymd_opt(2026, 3, 31).unwrap();
    assert_eq!(oldest_kept(today, 30), "2026-03-02");
    assert_eq!(oldest_kept(today, 1), "2026-03-31");
    assert!(f.prune(&oldest_kept(today, 30)));
    assert_eq!(
      f.days.keys().cloned().collect::<Vec<_>>(),
      vec!["2026-03-30", "2026-03-31"]
    );
    assert!(!f.prune(&oldest_kept(today, 30)));
    // Apagar uma TV mantém as outras; dias vazios somem.
    assert!(f.clear(Some("S1")));
    assert_eq!(f.days.len(), 1);
    assert!(!f.devices.contains_key("S1"));
    assert!(f.clear(None));
    assert_eq!(f, HistoryFile::default());
    assert!(!f.clear(None));
  }

  #[test]
  fn rows_filter_and_names() {
    let mut f = HistoryFile::default();
    f.add("2026-03-09", "S1", "12", "Netflix", 100, 50);
    f.add("2026-03-10", "S1", "12", "Netflix", 200, 150);
    f.add("2026-03-10", "S2", "837", "", 300, 0);
    f.add("2026-03-11", "S1", "12", "Netflix", 400, 0);
    f.devices.insert("S2".into(), "Quarto".into());
    let names = HashMap::from([("S1".to_string(), "Sala".to_string())]);
    let rows = f.rows("2026-03-10", "2026-03-11", None, &names);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].device_name, "Sala");
    assert_eq!(rows[0].playing_seconds, 150);
    // Sem nome atual: o gravado; sem nome do app: o id.
    assert_eq!(rows[1].device_name, "Quarto");
    assert_eq!(rows[1].app_name, "837");
    let only = f.rows("2026-03-01", "2026-03-31", Some("S2"), &names);
    assert_eq!(only.len(), 1);
    let v = serde_json::to_value(&rows[0]).unwrap();
    assert_eq!(v["deviceName"], json!("Sala"));
    assert_eq!(v["playingSeconds"], json!(150));
    assert!(parse_day("2026-02-30").is_err());
    assert!(parse_day("2026-02-28").is_ok());
  }

  #[test]
  fn playing_never_exceeds_total() {
    let mut f = HistoryFile::default();
    f.add("2026-03-10", "S1", "12", "Netflix", 10, 50);
    assert_eq!(f.days["2026-03-10"]["S1"]["12"].playing_seconds, 10);
  }

  #[test]
  fn csv_formatting_and_escaping() {
    assert_eq!(csv_field("Netflix"), "Netflix");
    assert_eq!(csv_field("TV, Sala"), "\"TV, Sala\"");
    assert_eq!(csv_field("O \"melhor\""), "\"O \"\"melhor\"\"\"");
    assert_eq!(csv_field("a\nb"), "\"a\nb\"");
    assert_eq!(csv_field("=HYPERLINK(1)"), "'=HYPERLINK(1)");
    assert_eq!(csv_field("-5,0"), "\"'-5,0\"");
    assert_eq!(csv_field("Início"), "Início");
    let rows = vec![UsageRow {
      day: "2026-03-10".into(),
      serial: "S1".into(),
      device_name: "Sala, 1º".into(),
      app_id: "12".into(),
      app_name: "Netflix".into(),
      seconds: 90,
      playing_seconds: 60,
    }];
    let csv = to_csv(&rows);
    assert!(csv.starts_with('\u{feff}'));
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').split("\r\n").collect();
    assert_eq!(
      lines[0],
      "date,device,serial,app_id,app_name,seconds,playing_seconds,minutes"
    );
    assert_eq!(lines[1], "2026-03-10,\"Sala, 1º\",S1,12,Netflix,90,60,1.5");
    assert_eq!(lines[2], "");
    assert_eq!(lines.len(), 3);
  }

  #[test]
  fn export_name_and_screensaver() {
    let dt = NaiveDate::from_ymd_opt(2026, 3, 7)
      .unwrap()
      .and_hms_opt(9, 5, 0)
      .unwrap();
    assert_eq!(export_file_name(dt), "RokuDeck-uso-20260307-0905.csv");
    assert!(screensaver_active(
      r#"<active-app><app id="12">Netflix</app><screensaver id="55545" type="ssvr">Aquarium</screensaver></active-app>"#
    ));
    assert!(!screensaver_active(
      r#"<active-app><app id="12">Netflix</app></active-app>"#
    ));
    assert!(!screensaver_active("not xml"));
  }

  #[test]
  fn save_only_when_dirty_and_interval_passed() {
    let tz = brt();
    let mut t = Tracker::new(HistoryFile::default(), 1000);
    assert!(!t.should_save(5000));
    assert!(t.take_pending(5000).is_none());
    t.observe(&tz, "S1", Some(&app("12", false)), 1000);
    t.observe(&tz, "S1", Some(&app("12", false)), 1020);
    assert!(!t.should_save(1020));
    assert!(t.should_save(1000 + SAVE_INTERVAL_SECS));
    assert!(t.take_pending(1100).is_some());
    assert!(t.take_pending(1100).is_none());
    t.remember_device("S1", "Sala");
    assert!(t.take_pending(1200).is_some());
    t.remember_device("S1", "Sala");
    assert!(t.take_pending(1300).is_none());
  }
}
