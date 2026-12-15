//! Controle parental: limite de tempo diário por app (por TV ou em todas).
//!
//! Quando ativado, uma tarefa consulta a cada 15 s o app ativo de cada
//! dispositivo conhecido que tenha alguma regra (pelo `last_ip`; quem não
//! responde é ignorado em silêncio) e soma o tempo de uso por
//! (dia, serial, app) enquanto o app está aberto. Ao atingir o limite com o
//! app aberto, envia `Home` (ou `PowerOff`) — de novo nas consultas seguintes
//! se o app for reaberto (no máximo uma vez por consulta).
//!
//! O uso fica em `parental_usage.json` (gravado no máximo a cada ~60 s, na
//! virada do dia e ao encerrar o app — ver [`flush`]; guarda ~14 dias). O
//! "dia" vira na hora `resetHour` local.
//!
//! Só funciona enquanto o RokuDeck está aberto (na bandeja) e o PC ligado.
//!
//! Eventos: `parental-usage-changed` (lista de [`UsageEntry`]) e
//! `parental-limit-reached` (`{ serial, deviceName, appName }`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::ecp;
use crate::i18n::{Msg, TrResult};
use crate::known::{KnownDevice, KnownDevices};
use crate::settings::SettingsState;
use crate::sleep_timer::KeyAction;
use crate::storage;

pub const USAGE_CHANGED_EVENT: &str = "parental-usage-changed";
pub const LIMIT_REACHED_EVENT: &str = "parental-limit-reached";

const FILE_NAME: &str = "parental_usage.json";
/// Regra que vale para todas as TVs.
pub const ALL_DEVICES: &str = "*";
pub const MAX_RULES: usize = 50;
pub const MAX_DAILY_MINUTES: u32 = 24 * 60;
const TICK: Duration = Duration::from_secs(15);
/// Intervalo máximo entre duas consultas para contar o tempo entre elas
/// (mais que isso: TV fora do ar, PC hibernou...).
const MAX_GAP_SECS: i64 = 45;
const SAVE_INTERVAL_SECS: i64 = 60;
const KEEP_DAYS: i64 = 14;

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ParentalRule {
  pub id: String,
  /// Serial da TV, ou `"*"` para todas (o limite vale para cada TV separadamente).
  pub serial: String,
  pub app_id: String,
  pub app_name: String,
  pub daily_minutes: u32,
  pub enabled: bool,
}

impl Default for ParentalRule {
  fn default() -> Self {
    Self {
      id: String::new(),
      serial: ALL_DEVICES.to_string(),
      app_id: String::new(),
      app_name: String::new(),
      daily_minutes: 60,
      enabled: true,
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ParentalSettings {
  pub enabled: bool,
  pub rules: Vec<ParentalRule>,
  pub action: KeyAction,
  /// Hora local (0–23) em que o uso do dia zera.
  pub reset_hour: u8,
}

impl Default for ParentalSettings {
  fn default() -> Self {
    Self {
      enabled: false,
      rules: Vec::new(),
      action: KeyAction::Home,
      reset_hour: 0,
    }
  }
}

impl ParentalSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.rules.len() > MAX_RULES {
      return Err(Msg::ParentalTooManyRules(MAX_RULES));
    }
    if self.reset_hour > 23 {
      return Err(Msg::ParentalInvalidResetHour);
    }
    let mut ids = HashSet::new();
    for r in &self.rules {
      if !(1..=MAX_DAILY_MINUTES).contains(&r.daily_minutes) {
        return Err(Msg::ParentalInvalidMinutes);
      }
      let serial_ok = r.serial == ALL_DEVICES
        || (!r.serial.is_empty()
          && r.serial.len() <= 64
          && r
            .serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
      let id_ok = !r.id.is_empty() && r.id.len() <= 64 && ids.insert(r.id.as_str());
      if !serial_ok
        || !id_ok
        || ecp::validate_app_id(&r.app_id).is_err()
        || r.app_name.chars().count() > 100
      {
        return Err(Msg::ParentalInvalidRule);
      }
    }
    Ok(())
  }
}

// ---------------------------------------------------------------------------
// Regras e uso (funções puras, testáveis)
// ---------------------------------------------------------------------------

pub fn rule_applies_to(rule: &ParentalRule, serial: &str) -> bool {
  rule.serial == ALL_DEVICES || rule.serial == serial
}

/// Algum dispositivo com regra ativa precisa ser consultado?
pub fn device_has_rules(rules: &[ParentalRule], serial: &str) -> bool {
  rules
    .iter()
    .any(|r| r.enabled && rule_applies_to(r, serial))
}

/// Regra que vale para (serial, app): a específica da TV tem prioridade sobre
/// a de "todas as TVs"; entre várias do mesmo nível, o menor limite.
pub fn effective_rule<'a>(
  rules: &'a [ParentalRule],
  serial: &str,
  app_id: &str,
) -> Option<&'a ParentalRule> {
  let candidates = || {
    rules
      .iter()
      .filter(move |r| r.enabled && !app_id.is_empty() && r.app_id == app_id)
  };
  candidates()
    .filter(|r| r.serial == serial)
    .min_by_key(|r| r.daily_minutes)
    .or_else(|| {
      candidates()
        .filter(|r| r.serial == ALL_DEVICES)
        .min_by_key(|r| r.daily_minutes)
    })
}

/// "AAAA-MM-DD" do dia de uso: o dia vira na hora `reset_hour` (horário local).
pub fn day_key(local: NaiveDateTime, reset_hour: u8) -> String {
  let d = (local - TimeDelta::hours(i64::from(reset_hour.min(23)))).date();
  format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

/// Segundos a somar entre a observação anterior e agora: só se o mesmo app
/// continuava aberto e o intervalo é plausível.
pub fn credit(prev: Option<&Observation>, app_id: &str, now: i64) -> u64 {
  match prev {
    Some(p) if p.app_id == app_id => {
      let gap = now - p.at;
      if gap > 0 && gap <= MAX_GAP_SECS {
        gap as u64
      } else {
        0
      }
    }
    _ => 0,
  }
}

/// Uso gravado: dia → serial → appId → segundos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageFile {
  pub days: BTreeMap<String, BTreeMap<String, BTreeMap<String, u64>>>,
}

impl UsageFile {
  pub fn get(&self, day: &str, serial: &str, app_id: &str) -> u64 {
    self
      .days
      .get(day)
      .and_then(|d| d.get(serial))
      .and_then(|s| s.get(app_id))
      .copied()
      .unwrap_or(0)
  }

  pub fn add(&mut self, day: &str, serial: &str, app_id: &str, secs: u64) {
    let v = self
      .days
      .entry(day.to_string())
      .or_default()
      .entry(serial.to_string())
      .or_default()
      .entry(app_id.to_string())
      .or_default();
    *v = v.saturating_add(secs);
  }

  /// Apaga os dias anteriores a `oldest_kept` ("AAAA-MM-DD" ordena como data).
  pub fn prune(&mut self, oldest_kept: &str) -> bool {
    let before = self.days.len();
    self.days.retain(|day, _| day.as_str() >= oldest_kept);
    self.days.len() != before
  }

  /// Zera o uso do dia (filtrando por serial e/ou app).
  pub fn reset(&mut self, day: &str, serial: Option<&str>, app_id: Option<&str>) -> bool {
    let Some(d) = self.days.get_mut(day) else {
      return false;
    };
    let mut changed = false;
    for (s, apps) in d.iter_mut() {
      if serial.is_some_and(|x| x != s) {
        continue;
      }
      let before = apps.len();
      apps.retain(|a, _| app_id.is_some_and(|x| x != a));
      changed |= apps.len() != before;
    }
    d.retain(|_, apps| !apps.is_empty());
    if d.is_empty() {
      self.days.remove(day);
    }
    changed
  }
}

/// Último app visto aberto num dispositivo (unix s).
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
  pub app_id: String,
  pub at: i64,
}

/// Acumulador de uso entre consultas.
#[derive(Debug, Default)]
pub struct Tracker {
  pub usage: UsageFile,
  last: HashMap<String, Observation>,
  dirty: bool,
  /// Algo mudou desde o último `parental-usage-changed`.
  changed: bool,
  last_save: i64,
  last_day: String,
}

impl Tracker {
  pub fn new(usage: UsageFile, now: i64) -> Self {
    Self {
      usage,
      last_save: now,
      ..Default::default()
    }
  }

  /// Registra o app ativo de um dispositivo (`None` = tela inicial, sem
  /// resposta...). Devolve a regra cujo limite foi atingido com o app aberto.
  pub fn observe(
    &mut self,
    rules: &[ParentalRule],
    serial: &str,
    active_app: Option<&str>,
    now: i64,
    day: &str,
  ) -> Option<ParentalRule> {
    let Some(rule) = active_app.and_then(|app| effective_rule(rules, serial, app)) else {
      self.last.remove(serial);
      return None;
    };
    let app = rule.app_id.as_str();
    let secs = credit(self.last.get(serial), app, now);
    if secs > 0 {
      self.usage.add(day, serial, app, secs);
      self.dirty = true;
      self.changed = true;
    }
    self.last.insert(
      serial.to_string(),
      Observation {
        app_id: app.to_string(),
        at: now,
      },
    );
    let limit = u64::from(rule.daily_minutes) * 60;
    (self.usage.get(day, serial, app) >= limit).then(|| rule.clone())
  }

  /// Virada de dia: apaga dias antigos. `oldest_kept` = primeiro dia mantido.
  pub fn roll_day(&mut self, day: &str, oldest_kept: &str) {
    if self.last_day != day {
      if !self.last_day.is_empty() {
        self.changed = true;
      }
      if self.usage.prune(oldest_kept) {
        self.dirty = true;
      }
    }
  }

  /// Hora de gravar? (mudou algo e passou o intervalo, ou o dia virou).
  pub fn should_save(&self, now: i64, day: &str) -> bool {
    self.dirty && (now - self.last_save >= SAVE_INTERVAL_SECS || day != self.last_day)
  }

  pub fn mark_saved(&mut self, now: i64) {
    self.dirty = false;
    self.last_save = now;
  }

  /// Uso ainda não gravado (e o marca como gravado); `None` se não há nada
  /// pendente. Chamar de novo sem uso novo devolve `None` (idempotente).
  pub fn take_pending(&mut self, now: i64) -> Option<UsageFile> {
    if !self.dirty {
      return None;
    }
    self.mark_saved(now);
    Some(self.usage.clone())
  }

  /// Fecha a consulta: lembra o dia e diz se vale emitir `parental-usage-changed`.
  pub fn finish_tick(&mut self, day: &str) -> bool {
    self.last_day = day.to_string();
    std::mem::take(&mut self.changed)
  }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEntry {
  pub serial: String,
  pub device_name: String,
  pub app_id: String,
  pub app_name: String,
  pub seconds_today: u64,
  pub limit_secs: u64,
}

/// Uso de hoje para cada (TV conhecida, app com regra ativa).
pub fn usage_report(
  rules: &[ParentalRule],
  devices: &[(String, String)],
  usage: &UsageFile,
  day: &str,
) -> Vec<UsageEntry> {
  let mut out = Vec::new();
  for (serial, name) in devices {
    let mut seen = HashSet::new();
    for r in rules
      .iter()
      .filter(|r| r.enabled && rule_applies_to(r, serial))
    {
      if !seen.insert(r.app_id.as_str()) {
        continue;
      }
      let Some(rule) = effective_rule(rules, serial, &r.app_id) else {
        continue;
      };
      out.push(UsageEntry {
        serial: serial.clone(),
        device_name: name.clone(),
        app_id: rule.app_id.clone(),
        app_name: if rule.app_name.is_empty() {
          rule.app_id.clone()
        } else {
          rule.app_name.clone()
        },
        seconds_today: usage.get(day, serial, &rule.app_id),
        limit_secs: u64::from(rule.daily_minutes) * 60,
      });
    }
  }
  out.sort_by(|a, b| {
    a.device_name
      .cmp(&b.device_name)
      .then_with(|| a.app_name.cmp(&b.app_name))
  });
  out
}

/// Dia atual e o mais antigo a manter, no horário local.
fn today(reset_hour: u8) -> (i64, String, String) {
  let now = Local::now();
  let local = now.naive_local();
  let day = day_key(local, reset_hour);
  let oldest = day_key(local - TimeDelta::days(KEEP_DAYS - 1), reset_hour);
  (now.timestamp(), day, oldest)
}

// ---------------------------------------------------------------------------
// Estado e tarefa
// ---------------------------------------------------------------------------

/// Gerenciado pelo Tauri (registrado em [`init`]).
#[derive(Default)]
pub struct ParentalState {
  tracker: Mutex<Option<Tracker>>,
  task: Mutex<Option<JoinHandle<()>>>,
}

impl ParentalState {
  fn with<R>(&self, app: &AppHandle, f: impl FnOnce(&mut Tracker) -> R) -> Result<R, Msg> {
    let mut guard = self.tracker.lock().map_err(|_| Msg::ParentalUnavailable)?;
    let tracker = guard.get_or_insert_with(|| Tracker::new(load(app), Local::now().timestamp()));
    Ok(f(tracker))
  }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LimitPayload {
  serial: String,
  device_name: String,
  app_name: String,
}

fn load(app: &AppHandle) -> UsageFile {
  let Ok(path) = storage::data_file(app, FILE_NAME) else {
    return UsageFile::default();
  };
  match std::fs::read_to_string(&path) {
    Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
      log::warn!("{FILE_NAME} inválido, ignorando: {e}");
      UsageFile::default()
    }),
    Err(_) => UsageFile::default(),
  }
}

fn write_usage(path: &Path, usage: &UsageFile) -> Result<(), Msg> {
  let json = serde_json::to_string(usage).map_err(|e| Msg::ParentalSaveFailed(e.to_string()))?;
  storage::write_atomic(path, &json).map_err(|e| e.into_msg(Msg::ParentalSaveFailed))
}

fn save(app: &AppHandle, usage: &UsageFile) -> Result<(), Msg> {
  write_usage(&storage::data_file(app, FILE_NAME)?, usage)
}

fn save_logged(app: &AppHandle, usage: &UsageFile) {
  if let Err(e) = save(app, usage) {
    log::warn!("{}", e.tr(crate::i18n::Lang::PtBr));
  }
}

fn report(app: &AppHandle) -> Result<Vec<UsageEntry>, Msg> {
  let cfg = app.state::<SettingsState>().get().parental;
  let devices: Vec<(String, String)> = app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .map(|d| crate::devices::aliased(app, d)) // [devices] nome exibido
    .map(|d| (d.serial, d.name))
    .collect();
  let (_, day, _) = today(cfg.reset_hour);
  app
    .state::<ParentalState>()
    .with(app, |t| usage_report(&cfg.rules, &devices, &t.usage, &day))
}

fn emit_usage(app: &AppHandle) {
  match report(app) {
    Ok(list) => {
      if let Err(e) = app.emit(USAGE_CHANGED_EVENT, list) {
        log::warn!("falha ao emitir {USAGE_CHANGED_EVENT}: {e}");
      }
    }
    Err(e) => log::warn!("{}", e.tr(crate::i18n::Lang::PtBr)),
  }
}

/// Uma consulta: app ativo de cada TV com regra, soma o uso e aplica limites.
async fn tick(app: &AppHandle) {
  let cfg = app.state::<SettingsState>().get().parental;
  if !cfg.enabled {
    return;
  }
  let targets: Vec<(KnownDevice, Ipv4Addr)> = app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .filter(|d| device_has_rules(&cfg.rules, &d.serial))
    .filter_map(|d| ecp::validate_ip(&d.last_ip).ok().map(|ip| (d, ip)))
    .collect();
  let results = futures::future::join_all(targets.iter().map(|(_, ip)| ecp::active_app(*ip))).await;

  let (now, day, oldest) = today(cfg.reset_hour);
  let state = app.state::<ParentalState>();
  let outcome = state.with(app, |t| {
    t.roll_day(&day, &oldest);
    let mut enforce = Vec::new();
    for ((device, ip), result) in targets.iter().zip(&results) {
      let active = result.as_ref().ok().and_then(|a| a.as_ref());
      if let Some(rule) = t.observe(
        &cfg.rules,
        &device.serial,
        active.map(|a| a.id.as_str()),
        now,
        &day,
      ) {
        let app_name = if rule.app_name.is_empty() {
          active.map(|a| a.name.clone()).unwrap_or(rule.app_id)
        } else {
          rule.app_name
        };
        enforce.push((crate::devices::aliased(app, device.clone()), *ip, app_name)); // [devices]
      }
    }
    let snapshot = t.should_save(now, &day).then(|| {
      t.mark_saved(now);
      t.usage.clone()
    });
    let changed = t.finish_tick(&day);
    (enforce, snapshot, changed)
  });
  let (enforce, snapshot, changed) = match outcome {
    Ok(o) => o,
    Err(e) => {
      log::warn!("{}", e.tr(crate::i18n::Lang::PtBr));
      return;
    }
  };
  if let Some(usage) = snapshot {
    save_logged(app, &usage);
  }
  for (device, ip, app_name) in &enforce {
    if let Err(e) = ecp::keypress(*ip, cfg.action.key()).await {
      log::warn!(
        "controle parental: falha ao enviar {} ({e:?})",
        cfg.action.key()
      );
      continue;
    }
    let payload = LimitPayload {
      serial: device.serial.clone(),
      device_name: device.name.clone(),
      app_name: app_name.clone(),
    };
    if let Err(e) = app.emit(LIMIT_REACHED_EVENT, payload) {
      log::warn!("falha ao emitir {LIMIT_REACHED_EVENT}: {e}");
    }
    crate::notifications::parental_limit(app, &device.name, app_name); // [notifications]
  }
  if changed || !enforce.is_empty() {
    emit_usage(app);
  }
}

fn start(app: &AppHandle) {
  let state = app.state::<ParentalState>();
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
  let state = app.state::<ParentalState>();
  if let Some(task) = state.task.lock().ok().and_then(|mut t| t.take()) {
    task.abort();
  }
  // Grava o que faltava e esquece as observações (o tempo parado não conta).
  let snapshot = state.with(app, |t| {
    t.last.clear();
    t.take_pending(Local::now().timestamp())
  });
  if let Ok(Some(usage)) = snapshot {
    save_logged(app, &usage);
  }
}

/// Grava na hora o uso ainda pendente (até ~60 s desde a última gravação).
/// Chamado ao encerrar o app (`RunEvent::Exit`, que no Windows também vem do
/// desligamento/saída da sessão, e "Sair" na bandeja). Rápido e idempotente:
/// sem uso novo, não grava nada; se o uso nunca foi carregado, também não.
pub fn flush(app: &AppHandle) {
  let Some(state) = app.try_state::<ParentalState>() else {
    return;
  };
  let pending = state
    .tracker
    .lock()
    .ok()
    .and_then(|mut t| t.as_mut()?.take_pending(Local::now().timestamp()));
  if let Some(usage) = pending {
    save_logged(app, &usage);
  }
}

/// Registra o estado e inicia a tarefa se ativado (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(ParentalState::default());
  if app.state::<SettingsState>().get().parental.enabled {
    start(app);
  }
}

pub fn on_settings_changed(app: &AppHandle, old: &ParentalSettings, new: &ParentalSettings) {
  if old.enabled != new.enabled {
    if new.enabled {
      start(app);
    } else {
      stop(app);
    }
  }
  if old.rules != new.rules || old.reset_hour != new.reset_hour {
    emit_usage(app);
  }
}

#[tauri::command]
pub fn get_parental_usage(
  app: AppHandle,
  settings: State<'_, SettingsState>,
) -> Result<Vec<UsageEntry>, String> {
  report(&app).tr_err(settings.lang())
}

/// Zera o uso de hoje (de uma TV e/ou de um app, ou tudo) e grava na hora.
#[tauri::command]
pub fn reset_parental_usage(
  app: AppHandle,
  state: State<'_, ParentalState>,
  settings: State<'_, SettingsState>,
  serial: Option<String>,
  app_id: Option<String>,
) -> Result<Vec<UsageEntry>, String> {
  let current = settings.get();
  let lang = current.lang();
  let (now, day, _) = today(current.parental.reset_hour);
  let snapshot = state
    .with(&app, |t| {
      t.usage
        .reset(&day, serial.as_deref(), app_id.as_deref())
        .then(|| {
          t.mark_saved(now);
          t.usage.clone()
        })
    })
    .tr_err(lang)?;
  if let Some(usage) = snapshot {
    save(&app, &usage).tr_err(lang)?;
  }
  let list = report(&app).tr_err(lang)?;
  if let Err(e) = app.emit(USAGE_CHANGED_EVENT, &list) {
    log::warn!("falha ao emitir {USAGE_CHANGED_EVENT}: {e}");
  }
  Ok(list)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::{Settings, apply_patch};
  use chrono::NaiveDate;
  use serde_json::json;

  fn rule(id: &str, serial: &str, app: &str, minutes: u32) -> ParentalRule {
    ParentalRule {
      id: id.into(),
      serial: serial.into(),
      app_id: app.into(),
      app_name: format!("App {app}"),
      daily_minutes: minutes,
      enabled: true,
    }
  }

  fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(y, m, d)
      .unwrap()
      .and_hms_opt(h, min, 0)
      .unwrap()
  }

  #[test]
  fn settings_defaults_and_json() {
    let s = ParentalSettings::default();
    assert!(!s.enabled);
    assert!(s.rules.is_empty());
    assert_eq!(s.action, KeyAction::Home);
    assert_eq!(s.reset_hour, 0);
    assert_eq!(Settings::default().parental, s);
    let next = apply_patch(
      &Settings::default(),
      json!({ "parental": { "enabled": true, "resetHour": 4, "rules": [
        { "id": "r1", "serial": "*", "appId": "12", "appName": "Netflix", "dailyMinutes": 90, "enabled": true }
      ] } }),
    )
    .unwrap();
    assert!(next.parental.enabled);
    assert_eq!(next.parental.reset_hour, 4);
    assert_eq!(next.parental.rules[0].daily_minutes, 90);
    let v = serde_json::to_value(&next).unwrap();
    assert_eq!(v["parental"]["rules"][0]["appId"], json!("12"));
    assert_eq!(v["parental"]["action"], json!("home"));
  }

  #[test]
  fn settings_validation() {
    let ok = |rules: Vec<ParentalRule>| {
      ParentalSettings {
        rules,
        ..Default::default()
      }
      .validate()
    };
    assert!(
      ok(vec![
        rule("a", "*", "12", 1),
        rule("b", "X01900ABCDEF", "tvinput.dtv", 1440)
      ])
      .is_ok()
    );
    assert_eq!(
      ok(vec![rule("a", "*", "12", 0)]),
      Err(Msg::ParentalInvalidMinutes)
    );
    assert_eq!(
      ok(vec![rule("a", "*", "12", 1441)]),
      Err(Msg::ParentalInvalidMinutes)
    );
    assert_eq!(
      ok(vec![rule("a", "*", "", 10)]),
      Err(Msg::ParentalInvalidRule)
    );
    assert_eq!(
      ok(vec![rule("a", "../x", "12", 10)]),
      Err(Msg::ParentalInvalidRule)
    );
    assert_eq!(
      ok(vec![rule("", "*", "12", 10)]),
      Err(Msg::ParentalInvalidRule)
    );
    assert_eq!(
      ok(vec![rule("a", "*", "12", 10), rule("a", "*", "13", 10)]),
      Err(Msg::ParentalInvalidRule)
    );
    let many = (0..=MAX_RULES)
      .map(|i| rule(&i.to_string(), "*", "12", 10))
      .collect();
    assert_eq!(ok(many), Err(Msg::ParentalTooManyRules(MAX_RULES)));
    let bad_hour = ParentalSettings {
      reset_hour: 24,
      ..Default::default()
    };
    assert_eq!(bad_hour.validate(), Err(Msg::ParentalInvalidResetHour));
    assert!(
      apply_patch(
        &Settings::default(),
        json!({ "parental": { "resetHour": 30 } })
      )
      .is_err()
    );
  }

  #[test]
  fn rule_matching_all_vs_specific() {
    let rules = vec![
      rule("all", "*", "12", 120),
      rule("sala", "SALA", "12", 30),
      rule("yt", "QUARTO", "837", 45),
      ParentalRule {
        enabled: false,
        ..rule("off", "*", "13", 5)
      },
    ];
    // A regra específica da TV vence a de todas as TVs.
    assert_eq!(effective_rule(&rules, "SALA", "12").unwrap().id, "sala");
    assert_eq!(effective_rule(&rules, "QUARTO", "12").unwrap().id, "all");
    assert_eq!(effective_rule(&rules, "QUARTO", "837").unwrap().id, "yt");
    assert!(effective_rule(&rules, "SALA", "837").is_none());
    // Regra desativada e tela inicial (id vazio) não contam.
    assert!(effective_rule(&rules, "SALA", "13").is_none());
    assert!(effective_rule(&rules, "SALA", "").is_none());
    assert!(device_has_rules(&rules, "OUTRA"));
    let only_specific = vec![rule("yt", "QUARTO", "837", 45)];
    assert!(device_has_rules(&only_specific, "QUARTO"));
    assert!(!device_has_rules(&only_specific, "SALA"));
  }

  #[test]
  fn day_key_with_reset_hour() {
    assert_eq!(day_key(at(2026, 12, 13, 0, 0), 0), "2026-12-13");
    assert_eq!(day_key(at(2026, 12, 13, 23, 59), 0), "2026-12-13");
    // Com virada às 4h, a madrugada ainda conta como o dia anterior.
    assert_eq!(day_key(at(2026, 12, 13, 3, 59), 4), "2026-12-12");
    assert_eq!(day_key(at(2026, 12, 13, 4, 0), 4), "2026-12-13");
    assert_eq!(day_key(at(2027, 1, 1, 1, 0), 2), "2026-12-31");
  }

  #[test]
  fn credit_only_for_same_app_within_gap() {
    let prev = Observation {
      app_id: "12".into(),
      at: 1000,
    };
    assert_eq!(credit(Some(&prev), "12", 1015), 15);
    assert_eq!(credit(Some(&prev), "12", 1045), 45);
    assert_eq!(credit(Some(&prev), "12", 1046), 0);
    assert_eq!(credit(Some(&prev), "837", 1015), 0);
    assert_eq!(credit(Some(&prev), "12", 1000), 0);
    assert_eq!(credit(None, "12", 1015), 0);
  }

  #[test]
  fn accumulates_and_enforces_limit() {
    let rules = vec![rule("r", "*", "12", 1)];
    let mut t = Tracker::new(UsageFile::default(), 0);
    let day = "2026-12-13";
    // Primeira observação só marca o início.
    assert!(t.observe(&rules, "S1", Some("12"), 1000, day).is_none());
    assert_eq!(t.usage.get(day, "S1", "12"), 0);
    assert!(t.observe(&rules, "S1", Some("12"), 1015, day).is_none());
    assert!(t.observe(&rules, "S1", Some("12"), 1030, day).is_none());
    // App sem regra / tela inicial: não conta e interrompe a sequência.
    assert!(t.observe(&rules, "S1", Some(""), 1045, day).is_none());
    assert!(t.observe(&rules, "S1", Some("12"), 1060, day).is_none());
    assert_eq!(t.usage.get(day, "S1", "12"), 30);
    assert!(t.observe(&rules, "S1", Some("12"), 1075, day).is_none());
    // 60 s = limite de 1 min: aplica a ação, e de novo se continuar aberto.
    assert_eq!(
      t.observe(&rules, "S1", Some("12"), 1090, day).unwrap().id,
      "r"
    );
    assert_eq!(t.usage.get(day, "S1", "12"), 60);
    assert!(t.observe(&rules, "S1", Some("12"), 1105, day).is_some());
    // Saiu do app (Home) e reabriu: aplica de novo logo na primeira consulta.
    assert!(t.observe(&rules, "S1", None, 1120, day).is_none());
    assert!(t.observe(&rules, "S1", Some("12"), 1135, day).is_some());
    assert_eq!(t.usage.get(day, "S1", "12"), 75);
    // Cada TV tem o seu uso, mesmo com a regra "*".
    assert!(t.observe(&rules, "S2", Some("12"), 1135, day).is_none());
    assert_eq!(t.usage.get(day, "S2", "12"), 0);
    assert!(t.finish_tick(day));
    assert!(!t.finish_tick(day));
  }

  #[test]
  fn day_rollover_starts_from_zero_and_saves() {
    let rules = vec![rule("r", "*", "12", 1)];
    let mut t = Tracker::new(UsageFile::default(), 0);
    let reset_hour = 4;
    let d1 = day_key(at(2026, 12, 13, 3, 59), reset_hour);
    t.roll_day(&d1, "2026-11-30");
    t.observe(&rules, "S1", Some("12"), 100, &d1);
    t.observe(&rules, "S1", Some("12"), 145, &d1);
    t.observe(&rules, "S1", Some("12"), 175, &d1);
    assert_eq!(t.usage.get(&d1, "S1", "12"), 75);
    assert!(t.observe(&rules, "S1", Some("12"), 176, &d1).is_some());
    t.finish_tick(&d1);
    // Ainda não deu 60 s desde a última gravação, mesmo dia: não grava.
    assert!(!t.should_save(30, &d1));
    assert!(t.should_save(60, &d1));
    // Às 4h vira o dia: o uso começa do zero e grava na hora.
    let d2 = day_key(at(2026, 12, 13, 4, 0), reset_hour);
    assert_ne!(d1, d2);
    t.roll_day(&d2, "2026-11-30");
    assert!(t.should_save(30, &d2));
    assert!(t.observe(&rules, "S1", Some("12"), 191, &d2).is_none());
    assert_eq!(t.usage.get(&d2, "S1", "12"), 15);
    assert_eq!(t.usage.get(&d1, "S1", "12"), 76);
    assert!(t.finish_tick(&d2));
    t.mark_saved(30);
    assert!(!t.should_save(31, &d2));
  }

  #[test]
  fn prune_and_reset() {
    let mut u = UsageFile::default();
    u.add("2026-11-01", "S1", "12", 10);
    u.add("2026-12-13", "S1", "12", 10);
    u.add("2026-12-13", "S1", "837", 20);
    u.add("2026-12-13", "S2", "12", 30);
    assert!(u.prune("2026-11-30"));
    assert!(!u.days.contains_key("2026-11-01"));
    assert!(!u.prune("2026-11-30"));

    let mut a = u.clone();
    assert!(a.reset("2026-12-13", Some("S1"), Some("12")));
    assert_eq!(a.get("2026-12-13", "S1", "12"), 0);
    assert_eq!(a.get("2026-12-13", "S1", "837"), 20);
    let mut b = u.clone();
    assert!(b.reset("2026-12-13", Some("S1"), None));
    assert_eq!(b.get("2026-12-13", "S2", "12"), 30);
    assert_eq!(b.get("2026-12-13", "S1", "837"), 0);
    let mut c = u.clone();
    assert!(c.reset("2026-12-13", None, Some("12")));
    assert_eq!(c.get("2026-12-13", "S1", "837"), 20);
    let mut d = u.clone();
    assert!(d.reset("2026-12-13", None, None));
    assert!(d.days.is_empty());
    assert!(!d.reset("2026-12-13", None, None));

    let json = serde_json::to_string(&u).unwrap();
    assert_eq!(serde_json::from_str::<UsageFile>(&json).unwrap(), u);
    assert_eq!(
      serde_json::from_str::<UsageFile>("{}").unwrap(),
      UsageFile::default()
    );
  }

  #[test]
  fn report_expands_all_devices_rule() {
    let rules = vec![
      rule("all", "*", "12", 60),
      rule("sala", "SALA", "12", 30),
      rule("yt", "QUARTO", "837", 45),
    ];
    let mut u = UsageFile::default();
    u.add("d", "SALA", "12", 600);
    let devices = vec![
      ("SALA".to_string(), "Sala".to_string()),
      ("QUARTO".to_string(), "Quarto".to_string()),
    ];
    let r = usage_report(&rules, &devices, &u, "d");
    assert_eq!(r.len(), 3);
    assert_eq!(
      (
        r[0].device_name.as_str(),
        r[0].app_id.as_str(),
        r[0].limit_secs
      ),
      ("Quarto", "12", 3600)
    );
    assert_eq!(
      (r[1].device_name.as_str(), r[1].app_id.as_str()),
      ("Quarto", "837")
    );
    assert_eq!(
      (
        r[2].device_name.as_str(),
        r[2].seconds_today,
        r[2].limit_secs
      ),
      ("Sala", 600, 1800)
    );
    let v = serde_json::to_value(&r[2]).unwrap();
    assert_eq!(
      v,
      json!({ "serial": "SALA", "deviceName": "Sala", "appId": "12", "appName": "App 12",
        "secondsToday": 600, "limitSecs": 1800 })
    );
  }

  #[test]
  fn flush_writes_pending_usage_once() {
    let dir = std::env::temp_dir().join(format!(
      "rokudeck-parental-flush-{}-{}",
      std::process::id(),
      Local::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let path = dir.join(FILE_NAME);
    let rules = vec![rule("r", "*", "12", 60)];
    let mut t = Tracker::new(UsageFile::default(), 100);
    // Nada observado ainda: nada a gravar.
    assert_eq!(t.take_pending(100), None);
    t.observe(&rules, "SALA", Some("12"), 100, "d");
    t.finish_tick("d");
    t.observe(&rules, "SALA", Some("12"), 115, "d");
    // Ainda não deu o intervalo de gravação: sem o flush, esses 15 s se perderiam.
    assert!(!t.should_save(115, "d"));
    let pending = t.take_pending(116).expect("uso pendente");
    write_usage(&path, &pending).unwrap();
    let saved: UsageFile = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.get("d", "SALA", "12"), 15);
    // Idempotente: sem uso novo, nada pendente.
    assert_eq!(t.take_pending(117), None);
    t.observe(&rules, "SALA", Some("12"), 130, "d");
    assert_eq!(
      t.take_pending(131).map(|u| u.get("d", "SALA", "12")),
      Some(30)
    );
    let _ = std::fs::remove_dir_all(&dir);
  }
}
