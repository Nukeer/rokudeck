//! Timer de desligamento ("Timer de desligar"): depois de N minutos, ou quando
//! o vídeo atual terminar, envia `PowerOff` (ou `Home`) para um dispositivo.
//!
//! - Um timer por dispositivo (chave = serial); iniciar outro substitui o anterior.
//! - Cada timer é uma tarefa tokio. Os timers ativos ficam também em
//!   `sleep_timers.json` (gravado a cada início/cancelamento/disparo e ao
//!   encerrar o app) e são restaurados ao abrir: "por minutos" volta com o
//!   tempo que falta; se venceu com o app fechado, NÃO dispara depois — é
//!   descartado e a interface avisa uma vez ([`take_expired_sleep_timers`]).
//!   "Ao fim do vídeo" volta a consultar o player (mesmas regras de desistência).
//! - O IP é resolvido pelo serial nos dispositivos conhecidos (`last_ip`), de
//!   novo na hora de disparar (o IP pode ter mudado).
//! - Eventos: `sleep-timer-changed` (lista completa), `sleep-timer-warning`
//!   (`{ serial, deviceName, secondsLeft }`) e `sleep-timer-fired`
//!   (`{ serial, deviceName, action, ok }`).

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::ecp::{self, PlayerInfo};
use crate::i18n::{Msg, TrResult};
use crate::known::KnownDevices;
use crate::settings::SettingsState;
use crate::storage;

pub const CHANGED_EVENT: &str = "sleep-timer-changed";
pub const WARNING_EVENT: &str = "sleep-timer-warning";
pub const FIRED_EVENT: &str = "sleep-timer-fired";

const FILE_NAME: &str = "sleep_timers.json";

/// Maior timer por minutos: 24 h.
pub const MAX_MINUTES: u32 = 24 * 60;
/// Maior antecedência do aviso: 15 min.
pub const MAX_WARN_SECS: u32 = 15 * 60;
/// Intervalo de consulta do player no modo "ao fim do vídeo".
const POLL_INTERVAL: Duration = Duration::from_secs(5);
/// Dispara quando faltar até isto para o fim (os apps raramente chegam a 100%).
const END_MARGIN_MS: u64 = 2000;
/// Falhas seguidas de consulta (TV desligada/fora da rede) antes de desistir: ~3 min.
const MAX_FAILURES: u32 = 36;
/// "Ao fim do vídeo" desiste depois disto sem nada terminar.
const END_OF_VIDEO_MAX_MS: u64 = 12 * 3600 * 1000;

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

/// Tecla enviada quando o tempo acaba (também usada pelo controle parental).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyAction {
  /// Desliga (em aparelhos que não são TV pode só entrar em espera).
  #[default]
  PowerOff,
  /// Volta para a tela inicial.
  Home,
}

impl KeyAction {
  pub fn key(self) -> &'static str {
    match self {
      KeyAction::PowerOff => "PowerOff",
      KeyAction::Home => "Home",
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SleepTimerSettings {
  /// Só mostra a interface; nada acontece até o usuário iniciar um timer.
  pub enabled: bool,
  pub action: KeyAction,
  /// Aviso antes de disparar, em segundos (0 = sem aviso).
  pub warn_before_secs: u32,
}

impl Default for SleepTimerSettings {
  fn default() -> Self {
    Self {
      enabled: true,
      action: KeyAction::PowerOff,
      warn_before_secs: 60,
    }
  }
}

impl SleepTimerSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.warn_before_secs > MAX_WARN_SECS {
      return Err(Msg::SleepTimerInvalidWarning);
    }
    Ok(())
  }
}

// ---------------------------------------------------------------------------
// Tipos expostos ao frontend
// ---------------------------------------------------------------------------

/// `{ "kind": "minutes", "minutes": 30 }` ou `{ "kind": "endOfVideo" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TimerMode {
  Minutes { minutes: u32 },
  EndOfVideo,
}

impl TimerMode {
  pub fn validate(&self) -> Result<(), Msg> {
    match self {
      TimerMode::Minutes { minutes } if !(1..=MAX_MINUTES).contains(minutes) => {
        Err(Msg::SleepTimerInvalidMinutes)
      }
      _ => Ok(()),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepTimer {
  pub serial: String,
  pub device_name: String,
  pub mode: TimerMode,
  /// Unix ms. `null` no modo "ao fim do vídeo" enquanto a duração for desconhecida.
  pub ends_at: Option<u64>,
  pub action: KeyAction,
  /// Unix ms.
  pub started_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WarningPayload {
  serial: String,
  device_name: String,
  seconds_left: u64,
}

/// Timer "por minutos" que venceu com o app fechado (não é disparado depois).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpiredTimer {
  pub serial: String,
  pub device_name: String,
  /// Unix ms.
  pub ends_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FiredPayload {
  serial: String,
  device_name: String,
  action: KeyAction,
  ok: bool,
}

// ---------------------------------------------------------------------------
// Lógica de "ao fim do vídeo" (pura, testável)
// ---------------------------------------------------------------------------

/// Próximo passo do modo "ao fim do vídeo".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EovStep {
  /// Continuar esperando; `remaining_ms` quando a duração é conhecida.
  Wait { remaining_ms: Option<u64> },
  /// Enviar a tecla agora.
  Fire,
  /// A TV parou de responder: encerrar o timer sem enviar nada.
  GiveUp,
}

/// Estado entre consultas do player.
#[derive(Debug, Clone, Default)]
pub struct EndOfVideo {
  /// Já vimos algo reproduzindo desde que o timer começou.
  pub has_played: bool,
  failures: u32,
}

impl EndOfVideo {
  /// Decide a partir de uma consulta ao player (`Err` = TV não respondeu).
  ///
  /// - Reproduzindo com duração conhecida (e não ao vivo): dispara quando a
  ///   posição chega a `duração − 2 s`.
  /// - Duração desconhecida (ex.: Netflix): dispara quando a reprodução para
  ///   ou o player fecha, desde que algo tenha sido reproduzido antes.
  /// - Pausado/carregando: espera.
  pub fn step(&mut self, poll: Result<Option<&PlayerInfo>, ()>) -> EovStep {
    let player = match poll {
      Err(()) => {
        self.failures += 1;
        return if self.failures >= MAX_FAILURES {
          EovStep::GiveUp
        } else {
          EovStep::Wait { remaining_ms: None }
        };
      }
      Ok(p) => p,
    };
    self.failures = 0;
    let state = player
      .map(|p| p.state.trim().to_ascii_lowercase())
      .unwrap_or_default();
    let remaining = player.and_then(remaining_ms);
    match state.as_str() {
      "play" => {
        self.has_played = true;
        match remaining {
          Some(r) if r <= END_MARGIN_MS => EovStep::Fire,
          r => EovStep::Wait { remaining_ms: r },
        }
      }
      "pause" | "buffer" | "startup" | "open" => EovStep::Wait {
        remaining_ms: remaining,
      },
      // "stop", "close", "none", vazio ou sem player.
      _ if self.has_played => EovStep::Fire,
      _ => EovStep::Wait { remaining_ms: None },
    }
  }
}

/// Tempo restante do conteúdo, se a duração for conhecida e não for ao vivo.
fn remaining_ms(p: &PlayerInfo) -> Option<u64> {
  if p.is_live {
    return None;
  }
  let duration = p.duration_ms.filter(|d| *d > 0)?;
  let position = p.position_ms?;
  Some(duration.saturating_sub(position))
}

/// Momento do aviso (unix ms) para um timer que termina em `ends_at`, ou
/// `None` se não houver aviso (desligado, ou já passou da hora de avisar).
pub fn warn_at(ends_at: u64, warn_secs: u32, now: u64) -> Option<u64> {
  if warn_secs == 0 {
    return None;
  }
  let at = ends_at.checked_sub(u64::from(warn_secs) * 1000)?;
  (at > now).then_some(at)
}

// ---------------------------------------------------------------------------
// Persistência entre execuções (pura, testável)
// ---------------------------------------------------------------------------

/// Conteúdo de `sleep_timers.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct TimersFile {
  timers: Vec<SleepTimer>,
}

/// O que fazer com um timer gravado ao abrir o app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restore {
  /// "Por minutos" ainda no futuro: volta com o tempo que falta.
  Rearm { ends_at: u64 },
  /// "Ao fim do vídeo": volta a consultar o player.
  Resume,
  /// "Por minutos" que venceu com o app fechado: descarta e avisa.
  Expired { ends_at: u64 },
  /// Inválido ou passou do limite do "ao fim do vídeo": descarta em silêncio.
  Drop,
}

pub fn restore_decision(timer: &SleepTimer, now: u64) -> Restore {
  match timer.mode {
    TimerMode::Minutes { .. } => match timer.ends_at {
      Some(at) if at > now => Restore::Rearm { ends_at: at },
      Some(at) => Restore::Expired { ends_at: at },
      None => Restore::Drop,
    },
    TimerMode::EndOfVideo if now.saturating_sub(timer.started_at) > END_OF_VIDEO_MAX_MS => {
      Restore::Drop
    }
    TimerMode::EndOfVideo => Restore::Resume,
  }
}

/// Lê os timers gravados (arquivo ausente ou inválido = nenhum).
fn read_timers(path: &Path) -> Vec<SleepTimer> {
  match std::fs::read_to_string(path) {
    Ok(text) => serde_json::from_str::<TimersFile>(&text)
      .map(|f| f.timers)
      .unwrap_or_else(|e| {
        log::warn!("{FILE_NAME} inválido, ignorando: {e}");
        Vec::new()
      }),
    Err(_) => Vec::new(),
  }
}

/// Grava os timers; sem timers, apaga o arquivo.
fn write_timers(path: &Path, timers: &[SleepTimer]) -> Result<(), String> {
  if timers.is_empty() {
    return match std::fs::remove_file(path) {
      Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
      _ => Ok(()),
    };
  }
  let file = TimersFile {
    timers: timers.to_vec(),
  };
  let json = serde_json::to_string(&file).map_err(|e| e.to_string())?;
  storage::write_atomic(path, &json).map_err(|e| format!("{e:?}"))
}

// ---------------------------------------------------------------------------
// Estado
// ---------------------------------------------------------------------------

struct Entry {
  id: u64,
  timer: SleepTimer,
  handle: JoinHandle<()>,
}

/// Timers ativos (gerenciado pelo Tauri, registrado em [`init`]).
#[derive(Default)]
pub struct SleepTimers {
  entries: Mutex<HashMap<String, Entry>>,
  next_id: AtomicU64,
  /// Serializa as gravações de `sleep_timers.json` (a última vence).
  save_lock: Mutex<()>,
  /// Vencidos com o app fechado, até a interface buscar.
  expired: Mutex<Vec<ExpiredTimer>>,
}

impl SleepTimers {
  pub fn list(&self) -> Vec<SleepTimer> {
    let mut out: Vec<SleepTimer> = self
      .entries
      .lock()
      .map(|m| m.values().map(|e| e.timer.clone()).collect())
      .unwrap_or_default();
    out.sort_by(|a, b| {
      a.device_name
        .cmp(&b.device_name)
        .then_with(|| a.serial.cmp(&b.serial))
    });
    out
  }

  fn is_current(&self, serial: &str, id: u64) -> bool {
    self
      .entries
      .lock()
      .map(|m| m.get(serial).is_some_and(|e| e.id == id))
      .unwrap_or(false)
  }

  /// Remove o timer se ainda for o mesmo (não um que o substituiu).
  fn remove_if(&self, serial: &str, id: u64) -> Option<SleepTimer> {
    let mut map = self.entries.lock().ok()?;
    if map.get(serial).is_some_and(|e| e.id == id) {
      map.remove(serial).map(|e| e.timer)
    } else {
      None
    }
  }

  /// Atualiza a previsão de término; `true` se mudou de forma relevante.
  fn update_ends_at(&self, serial: &str, id: u64, ends_at: Option<u64>) -> bool {
    let Ok(mut map) = self.entries.lock() else {
      return false;
    };
    let Some(e) = map.get_mut(serial).filter(|e| e.id == id) else {
      return false;
    };
    let relevant = match (e.timer.ends_at, ends_at) {
      (Some(a), Some(b)) => a.abs_diff(b) > 3000,
      (a, b) => a.is_some() != b.is_some(),
    };
    if relevant {
      e.timer.ends_at = ends_at;
    }
    relevant
  }

  pub fn cancel(&self, serial: &str) -> bool {
    let removed = self.entries.lock().ok().and_then(|mut m| m.remove(serial));
    match removed {
      Some(e) => {
        e.handle.abort();
        true
      }
      None => false,
    }
  }

  pub fn cancel_all(&self) -> bool {
    let drained: Vec<Entry> = self
      .entries
      .lock()
      .map(|mut m| m.drain().map(|(_, e)| e).collect())
      .unwrap_or_default();
    let any = !drained.is_empty();
    for e in drained {
      e.handle.abort();
    }
    any
  }
}

pub fn now_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0)
}

/// Dorme até o instante `at` (unix ms) em fatias, recalculando pelo relógio
/// (se o PC hibernar, o timer dispara assim que ele voltar).
async fn sleep_until_ms(at: u64) {
  loop {
    let now = now_ms();
    if now >= at {
      return;
    }
    let chunk = (at - now).min(30_000);
    tokio::time::sleep(Duration::from_millis(chunk)).await;
  }
}

fn emit_changed(app: &AppHandle) {
  let list = app.state::<SleepTimers>().list();
  if let Err(e) = app.emit(CHANGED_EVENT, list) {
    log::warn!("falha ao emitir {CHANGED_EVENT}: {e}");
  }
}

/// Grava os timers ativos em `sleep_timers.json` (sem timers, apaga o arquivo).
/// Chamado a cada início/cancelamento/disparo e ao encerrar o app; idempotente.
pub fn persist(app: &AppHandle) {
  let Some(timers) = app.try_state::<SleepTimers>() else {
    return;
  };
  let Ok(path) = storage::data_file(app, FILE_NAME) else {
    return;
  };
  let _guard = timers.save_lock.lock();
  if let Err(e) = write_timers(&path, &timers.list()) {
    log::warn!("falha ao gravar {FILE_NAME}: {e}");
  }
}

/// A lista mudou de forma persistente: avisa o frontend e grava.
fn changed(app: &AppHandle) {
  emit_changed(app);
  persist(app);
}

fn resolve(app: &AppHandle, serial: &str) -> Result<(Ipv4Addr, String), Msg> {
  let device = app
    .state::<KnownDevices>()
    .get(app, serial)?
    .ok_or_else(|| Msg::UnknownDevice(serial.to_string()))?;
  let ip = ecp::validate_ip(&device.last_ip)?;
  Ok((ip, crate::devices::display_name(app, serial, &device.name))) // [devices]
}

/// Envia a tecla, remove o timer e avisa o frontend.
async fn fire(app: &AppHandle, serial: &str, id: u64, action: KeyAction, fallback_ip: Ipv4Addr) {
  let timers = app.state::<SleepTimers>();
  if !timers.is_current(serial, id) {
    return;
  }
  let ip = resolve(app, serial)
    .map(|(ip, _)| ip)
    .unwrap_or(fallback_ip);
  let ok = match ecp::keypress(ip, action.key()).await {
    Ok(()) => true,
    Err(e) => {
      log::warn!(
        "timer de desligamento: falha ao enviar {} ({e:?})",
        action.key()
      );
      false
    }
  };
  if let Some(timer) = timers.remove_if(serial, id) {
    crate::notifications::sleep_timer_fired(app, &timer.device_name, action, ok); // [notifications]
    let payload = FiredPayload {
      serial: timer.serial,
      device_name: timer.device_name,
      action,
      ok,
    };
    if let Err(e) = app.emit(FIRED_EVENT, payload) {
      log::warn!("falha ao emitir {FIRED_EVENT}: {e}");
    }
    changed(app);
  }
}

fn emit_warning(app: &AppHandle, serial: &str, device_name: &str, seconds_left: u64) {
  let payload = WarningPayload {
    serial: serial.to_string(),
    device_name: device_name.to_string(),
    seconds_left,
  };
  if let Err(e) = app.emit(WARNING_EVENT, payload) {
    log::warn!("falha ao emitir {WARNING_EVENT}: {e}");
  }
  crate::notifications::sleep_timer_warning(app, device_name, seconds_left); // [notifications]
}

struct Job {
  app: AppHandle,
  serial: String,
  device_name: String,
  id: u64,
  action: KeyAction,
  warn_secs: u32,
  ip: Ipv4Addr,
  /// Unix ms (para o limite do "ao fim do vídeo" valer entre execuções).
  started_at: u64,
}

async fn run_minutes(job: Job, ends_at: u64) {
  if let Some(at) = warn_at(ends_at, job.warn_secs, now_ms()) {
    sleep_until_ms(at).await;
    let left = ends_at.saturating_sub(now_ms()).div_ceil(1000);
    emit_warning(&job.app, &job.serial, &job.device_name, left);
  }
  sleep_until_ms(ends_at).await;
  fire(&job.app, &job.serial, job.id, job.action, job.ip).await;
}

async fn run_end_of_video(job: Job) {
  let started = job.started_at;
  let mut eov = EndOfVideo::default();
  let mut warned = false;
  loop {
    let timers = job.app.state::<SleepTimers>();
    if now_ms().saturating_sub(started) > END_OF_VIDEO_MAX_MS {
      if timers.remove_if(&job.serial, job.id).is_some() {
        changed(&job.app);
      }
      return;
    }
    let ip = resolve(&job.app, &job.serial)
      .map(|(ip, _)| ip)
      .unwrap_or(job.ip);
    let poll = ecp::media_player(ip).await;
    let step = eov.step(poll.as_ref().map(|p| p.as_ref()).map_err(|_| ()));
    let mut wait = POLL_INTERVAL;
    match step {
      EovStep::Fire => {
        fire(&job.app, &job.serial, job.id, job.action, job.ip).await;
        return;
      }
      EovStep::GiveUp => {
        log::info!("timer de desligamento: {} parou de responder", job.serial);
        if timers.remove_if(&job.serial, job.id).is_some() {
          changed(&job.app);
        }
        return;
      }
      EovStep::Wait { remaining_ms } => {
        let ends_at = remaining_ms.map(|r| now_ms() + r);
        if timers.update_ends_at(&job.serial, job.id, ends_at) {
          emit_changed(&job.app);
        }
        if let Some(r) = remaining_ms {
          if !warned && job.warn_secs > 0 && r <= u64::from(job.warn_secs) * 1000 {
            warned = true;
            emit_warning(&job.app, &job.serial, &job.device_name, r.div_ceil(1000));
          }
          // Perto do fim, consulta de novo logo antes da margem.
          let until_margin = r.saturating_sub(END_MARGIN_MS).max(500);
          wait = wait.min(Duration::from_millis(until_margin));
        }
      }
    }
    tokio::time::sleep(wait).await;
  }
}

// ---------------------------------------------------------------------------
// Integração com o app
// ---------------------------------------------------------------------------

/// Cria a tarefa do timer e o registra (substituindo o anterior do mesmo serial).
fn insert(
  app: &AppHandle,
  timers: &SleepTimers,
  timer: SleepTimer,
  warn_secs: u32,
  ip: Ipv4Addr,
) -> Result<(), Msg> {
  let id = timers.next_id.fetch_add(1, Ordering::Relaxed) + 1;
  let job = Job {
    app: app.clone(),
    serial: timer.serial.clone(),
    device_name: timer.device_name.clone(),
    id,
    action: timer.action,
    warn_secs,
    ip,
    started_at: timer.started_at,
  };
  // A tarefa só consulta o estado depois de inserida (o lock está conosco).
  let mut map = timers
    .entries
    .lock()
    .map_err(|_| Msg::SleepTimerUnavailable)?;
  let handle = match (&timer.mode, timer.ends_at) {
    (TimerMode::Minutes { .. }, Some(at)) => tauri::async_runtime::spawn(run_minutes(job, at)),
    _ => tauri::async_runtime::spawn(run_end_of_video(job)),
  };
  let entry = Entry { id, timer, handle };
  if let Some(old) = map.insert(entry.timer.serial.clone(), entry) {
    old.handle.abort();
  }
  Ok(())
}

/// Restaura os timers gravados (ver o comentário do módulo).
fn restore(app: &AppHandle) {
  let Ok(path) = storage::data_file(app, FILE_NAME) else {
    return;
  };
  let cfg = app.state::<SettingsState>().get().sleep_timer;
  if !cfg.enabled {
    let _ = write_timers(&path, &[]);
    return;
  }
  let saved = read_timers(&path);
  if saved.is_empty() {
    return;
  }
  let now = now_ms();
  let timers = app.state::<SleepTimers>();
  let mut expired = Vec::new();
  for mut timer in saved {
    match restore_decision(&timer, now) {
      Restore::Expired { ends_at } => {
        log::info!(
          "timer de desligamento de {} venceu com o app fechado; descartado",
          timer.serial
        );
        expired.push(ExpiredTimer {
          serial: timer.serial,
          device_name: timer.device_name,
          ends_at,
        });
        continue;
      }
      Restore::Drop => {
        log::info!("timer de desligamento de {} descartado", timer.serial);
        continue;
      }
      Restore::Resume => timer.ends_at = None,
      Restore::Rearm { .. } => {}
    }
    let restored = resolve(app, &timer.serial).and_then(|(ip, name)| {
      timer.device_name = name;
      insert(app, &timers, timer.clone(), cfg.warn_before_secs, ip)
    });
    match restored {
      Ok(()) => log::info!("timer de desligamento de {} restaurado", timer.serial),
      Err(e) => log::warn!(
        "timer de desligamento de {} descartado: {}",
        timer.serial,
        e.tr(crate::i18n::Lang::PtBr)
      ),
    }
  }
  if let Ok(mut list) = timers.expired.lock() {
    list.extend(expired);
  }
  // Regrava só o que foi de fato restaurado.
  persist(app);
}

/// Registra o estado e restaura os timers gravados (chamado no `setup`,
/// depois das configurações; os dispositivos conhecidos são lidos sob demanda).
pub fn init(app: &AppHandle) {
  app.manage(SleepTimers::default());
  restore(app);
}

/// Desativar a funcionalidade cancela todos os timers (e apaga o arquivo).
pub fn on_settings_changed(app: &AppHandle, old: &SleepTimerSettings, new: &SleepTimerSettings) {
  if old.enabled && !new.enabled && app.state::<SleepTimers>().cancel_all() {
    changed(app);
  }
}

#[tauri::command]
pub fn start_sleep_timer(
  app: AppHandle,
  timers: State<'_, SleepTimers>,
  settings: State<'_, SettingsState>,
  serial: String,
  mode: TimerMode,
) -> Result<SleepTimer, String> {
  let current = settings.get();
  let lang = current.lang();
  let cfg = current.sleep_timer;
  if !cfg.enabled {
    return Err(Msg::SleepTimerDisabled.tr(lang));
  }
  mode.validate().tr_err(lang)?;
  let (ip, device_name) = resolve(&app, &serial).tr_err(lang)?;

  let now = now_ms();
  let ends_at = match mode {
    TimerMode::Minutes { minutes } => Some(now + u64::from(minutes) * 60_000),
    TimerMode::EndOfVideo => None,
  };
  let timer = SleepTimer {
    serial,
    device_name,
    mode,
    ends_at,
    action: cfg.action,
    started_at: now,
  };
  insert(&app, &timers, timer.clone(), cfg.warn_before_secs, ip).tr_err(lang)?;
  changed(&app);
  Ok(timer)
}

#[tauri::command]
pub fn cancel_sleep_timer(app: AppHandle, timers: State<'_, SleepTimers>, serial: String) {
  if timers.cancel(&serial) {
    changed(&app);
  }
}

#[tauri::command]
pub fn get_sleep_timers(timers: State<'_, SleepTimers>) -> Vec<SleepTimer> {
  timers.list()
}

/// Timers que venceram com o app fechado; devolve uma vez e esvazia.
#[tauri::command]
pub fn take_expired_sleep_timers(timers: State<'_, SleepTimers>) -> Vec<ExpiredTimer> {
  timers
    .expired
    .lock()
    .map(|mut l| std::mem::take(&mut *l))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::{Settings, apply_patch};
  use serde_json::json;

  fn player(state: &str, pos: Option<u64>, dur: Option<u64>, live: bool) -> PlayerInfo {
    PlayerInfo {
      state: state.into(),
      position_ms: pos,
      duration_ms: dur,
      is_live: live,
      title: None,
    }
  }

  #[test]
  fn settings_defaults_and_json() {
    let s = SleepTimerSettings::default();
    assert!(s.enabled);
    assert_eq!(s.action, KeyAction::PowerOff);
    assert_eq!(s.warn_before_secs, 60);
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(
      v,
      json!({ "enabled": true, "action": "powerOff", "warnBeforeSecs": 60 })
    );
    // Campos faltando usam o padrão.
    let partial: SleepTimerSettings = serde_json::from_value(json!({ "action": "home" })).unwrap();
    assert_eq!(partial.action, KeyAction::Home);
    assert!(partial.enabled);
    assert_eq!(
      Settings::default().sleep_timer,
      SleepTimerSettings::default()
    );
  }

  #[test]
  fn settings_validation() {
    let cur = Settings::default();
    let next = apply_patch(
      &cur,
      json!({ "sleepTimer": { "warnBeforeSecs": 0, "action": "home" } }),
    )
    .unwrap();
    assert_eq!(next.sleep_timer.warn_before_secs, 0);
    assert_eq!(next.sleep_timer.action, KeyAction::Home);
    assert_eq!(
      apply_patch(&cur, json!({ "sleepTimer": { "warnBeforeSecs": 901 } })),
      Err(Msg::SleepTimerInvalidWarning)
    );
    assert!(apply_patch(&cur, json!({ "sleepTimer": { "action": "reboot" } })).is_err());
  }

  #[test]
  fn mode_json_and_validation() {
    let m: TimerMode = serde_json::from_value(json!({ "kind": "minutes", "minutes": 30 })).unwrap();
    assert_eq!(m, TimerMode::Minutes { minutes: 30 });
    let e: TimerMode = serde_json::from_value(json!({ "kind": "endOfVideo" })).unwrap();
    assert_eq!(e, TimerMode::EndOfVideo);
    assert_eq!(
      serde_json::to_value(&e).unwrap(),
      json!({ "kind": "endOfVideo" })
    );
    assert!(m.validate().is_ok() && e.validate().is_ok());
    assert!(TimerMode::Minutes { minutes: 0 }.validate().is_err());
    assert!(TimerMode::Minutes { minutes: 1441 }.validate().is_err());
    assert!(TimerMode::Minutes { minutes: 1440 }.validate().is_ok());
    assert!(serde_json::from_value::<TimerMode>(json!({ "kind": "soon" })).is_err());
  }

  #[test]
  fn timer_json_is_camel_case() {
    let t = SleepTimer {
      serial: "S1".into(),
      device_name: "Sala".into(),
      mode: TimerMode::Minutes { minutes: 15 },
      ends_at: None,
      action: KeyAction::Home,
      started_at: 7,
    };
    assert_eq!(
      serde_json::to_value(&t).unwrap(),
      json!({
        "serial": "S1", "deviceName": "Sala", "mode": { "kind": "minutes", "minutes": 15 },
        "endsAt": null, "action": "home", "startedAt": 7
      })
    );
  }

  #[test]
  fn end_of_video_with_known_duration() {
    let mut eov = EndOfVideo::default();
    let p = player("play", Some(60_000), Some(120_000), false);
    assert_eq!(
      eov.step(Ok(Some(&p))),
      EovStep::Wait {
        remaining_ms: Some(60_000)
      }
    );
    // Pausado: espera, mantendo a previsão.
    let p = player("pause", Some(100_000), Some(120_000), false);
    assert_eq!(
      eov.step(Ok(Some(&p))),
      EovStep::Wait {
        remaining_ms: Some(20_000)
      }
    );
    // Chegou a duração − 2 s.
    let p = player("play", Some(118_000), Some(120_000), false);
    assert_eq!(eov.step(Ok(Some(&p))), EovStep::Fire);
  }

  #[test]
  fn end_of_video_fires_when_playback_stops_after_playing() {
    let mut eov = EndOfVideo::default();
    // Nada tocando ainda: espera (não dispara só porque está parado).
    assert_eq!(eov.step(Ok(None)), EovStep::Wait { remaining_ms: None });
    let stopped = player("stop", None, None, false);
    assert_eq!(
      eov.step(Ok(Some(&stopped))),
      EovStep::Wait { remaining_ms: None }
    );
    // Duração desconhecida (Netflix): espera enquanto reproduz.
    let netflix = player("play", Some(5_000), None, false);
    assert_eq!(
      eov.step(Ok(Some(&netflix))),
      EovStep::Wait { remaining_ms: None }
    );
    assert!(eov.has_played);
    let buffering = player("buffer", None, None, false);
    assert_eq!(
      eov.step(Ok(Some(&buffering))),
      EovStep::Wait { remaining_ms: None }
    );
    // Parou ou fechou depois de reproduzir: dispara.
    let mut a = eov.clone();
    assert_eq!(a.step(Ok(Some(&stopped))), EovStep::Fire);
    let closed = player("close", None, None, false);
    let mut b = eov.clone();
    assert_eq!(b.step(Ok(Some(&closed))), EovStep::Fire);
    assert_eq!(eov.step(Ok(None)), EovStep::Fire);
  }

  #[test]
  fn end_of_video_ignores_live_duration_and_gives_up_when_unreachable() {
    let mut eov = EndOfVideo::default();
    // Ao vivo: posição ≥ duração não significa fim.
    let live = player("play", Some(10_000), Some(10_000), true);
    assert_eq!(
      eov.step(Ok(Some(&live))),
      EovStep::Wait { remaining_ms: None }
    );
    let mut eov = EndOfVideo::default();
    for _ in 0..MAX_FAILURES - 1 {
      assert_eq!(eov.step(Err(())), EovStep::Wait { remaining_ms: None });
    }
    // Uma resposta zera a contagem.
    let p = player("play", None, None, false);
    eov.step(Ok(Some(&p)));
    for _ in 0..MAX_FAILURES - 1 {
      assert_eq!(eov.step(Err(())), EovStep::Wait { remaining_ms: None });
    }
    assert_eq!(eov.step(Err(())), EovStep::GiveUp);
  }

  #[test]
  fn warning_time() {
    assert_eq!(warn_at(100_000, 60, 0), Some(40_000));
    assert_eq!(warn_at(100_000, 0, 0), None);
    // Timer mais curto que o aviso, ou já passou da hora de avisar.
    assert_eq!(warn_at(30_000, 60, 0), None);
    assert_eq!(warn_at(100_000, 60, 40_000), None);
  }

  #[test]
  fn key_action_keys_are_valid_ecp_keys() {
    for a in [KeyAction::PowerOff, KeyAction::Home] {
      assert!(ecp::validate_key(a.key()).is_ok());
    }
    assert_eq!(
      serde_json::to_value(KeyAction::PowerOff).unwrap(),
      json!("powerOff")
    );
  }

  fn saved(mode: TimerMode, ends_at: Option<u64>, started_at: u64) -> SleepTimer {
    SleepTimer {
      serial: "S1".into(),
      device_name: "Sala".into(),
      mode,
      ends_at,
      action: KeyAction::PowerOff,
      started_at,
    }
  }

  #[test]
  fn restore_minutes_rearms_only_in_the_future() {
    let m = TimerMode::Minutes { minutes: 30 };
    let now = 10_000_000;
    assert_eq!(
      restore_decision(&saved(m.clone(), Some(now + 60_000), now - 1), now),
      Restore::Rearm {
        ends_at: now + 60_000
      }
    );
    // Venceu com o app fechado: não dispara depois.
    assert_eq!(
      restore_decision(&saved(m.clone(), Some(now - 1), now - 1_800_000), now),
      Restore::Expired { ends_at: now - 1 }
    );
    assert_eq!(
      restore_decision(&saved(m.clone(), Some(now), now - 1_800_000), now),
      Restore::Expired { ends_at: now }
    );
    assert_eq!(restore_decision(&saved(m, None, now), now), Restore::Drop);
  }

  #[test]
  fn restore_end_of_video_resumes_until_the_limit() {
    let now = END_OF_VIDEO_MAX_MS + 10_000;
    let eov = |started| saved(TimerMode::EndOfVideo, Some(now - 5), started);
    assert_eq!(restore_decision(&eov(now - 60_000), now), Restore::Resume);
    assert_eq!(
      restore_decision(&eov(now - END_OF_VIDEO_MAX_MS), now),
      Restore::Resume
    );
    assert_eq!(
      restore_decision(&eov(now - END_OF_VIDEO_MAX_MS - 1), now),
      Restore::Drop
    );
  }

  #[test]
  fn timers_file_round_trip() {
    let dir = std::env::temp_dir().join(format!(
      "rokudeck-sleep-timers-{}-{}",
      std::process::id(),
      now_ms()
    ));
    let path = dir.join(FILE_NAME);
    // Sem arquivo: nenhum timer; gravar lista vazia sem arquivo não falha.
    assert!(read_timers(&path).is_empty());
    write_timers(&path, &[]).unwrap();
    let list = vec![
      saved(TimerMode::Minutes { minutes: 15 }, Some(123), 7),
      SleepTimer {
        serial: "S2".into(),
        action: KeyAction::Home,
        ..saved(TimerMode::EndOfVideo, None, 9)
      },
    ];
    write_timers(&path, &list).unwrap();
    assert_eq!(read_timers(&path), list);
    // Lista vazia apaga o arquivo.
    write_timers(&path, &[]).unwrap();
    assert!(!path.exists());
    // Arquivo inválido é ignorado.
    std::fs::write(&path, "{ não é json").unwrap();
    assert!(read_timers(&path).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
