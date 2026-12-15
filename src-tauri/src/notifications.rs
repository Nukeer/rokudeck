//! Notificações do Windows (toasts) via `tauri-plugin-notification`, usado só
//! pelo Rust.
//!
//! - Desligadas por padrão. Com `notifications.enabled`, cada tipo
//!   ([`NotificationKind`]) tem o seu interruptor em `notifications.kinds`.
//! - Ponto único de envio: [`notify`], que confere as configurações antes de
//!   mostrar. Outras funcionalidades chamam `notify` (ou um dos atalhos
//!   abaixo, que já montam o texto traduzido) numa linha marcada com
//!   `// [notifications]`.
//! - Clicar na notificação traz a janela do RokuDeck para a frente (no Windows,
//!   só enquanto o toast está na tela, não depois de ir para a Central de Ações).
//! - Monitor em segundo plano (só se ativado e algum tipo precisar): a cada
//!   30 s lê o `power-mode` de cada TV conhecida (TV ligou / desligou) e, a cada
//!   60 s, o programa do canal sintonizado na TV ao vivo (programa começou).
//!   Só consultas de leitura; nada é enviado à TV.
//!
//! Identidade no Windows: o toast usa o identificador do app (AUMID), que só
//! existe no app instalado (NSIS). Rodando de `target/debug` ou
//! `target/release` (`npm run tauri dev`), o plugin usa a identidade do
//! PowerShell: a notificação aparece como "Windows PowerShell", sem o ícone.
//!
//! # Como adicionar um tipo de notificação
//!
//! 1. Uma variante em [`NotificationKind`] (e no `match` de
//!    [`NotificationKinds::get`]).
//! 2. Um campo `bool` em [`NotificationKinds`] (e o padrão no `Default`).
//! 3. No frontend, o campo em `src/lib/notifications.ts` e o rótulo/descrição
//!    em `notifications.kinds.*` nos dicionários de `src/lib/i18n/`.
//!
//! Depois é só chamar `crate::notifications::notify(app, NotificationKind::X, título, corpo)`.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_notification::NotificationExt;

use crate::ecp::{self, ActiveTvChannel, EcpError};
use crate::i18n::{Lang, Msg, TrResult};
use crate::known::KnownDevices;
use crate::macros::MacroOrigin;
use crate::settings::SettingsState;
use crate::sleep_timer::KeyAction;

/// Intervalo do monitor (power-mode das TVs).
const TICK: Duration = Duration::from_secs(30);
/// O programa da TV ao vivo é consultado a cada `PROGRAM_EVERY` ciclos (~60 s).
const PROGRAM_EVERY: u64 = 2;
/// Observações seguidas de "desligada" antes de avisar (soluços de Wi-Fi).
const OFF_CONFIRMATIONS: u8 = 2;
/// App da TV ao vivo (sintonizador).
const LIVE_TV_APP_ID: &str = "tvinput.dtv";

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

/// Tipos de notificação. Cada um tem um interruptor em [`NotificationKinds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationKind {
  /// TV ligou / desligou (monitor em segundo plano).
  TvPower,
  /// Controle parental: limite diário atingido.
  ParentalLimit,
  /// Timer de desligar: aviso antes e disparo.
  SleepTimer,
  /// TV ao vivo: começou outro programa no canal sintonizado.
  ProgramStart,
  /// Agendamento executado automaticamente (por padrão, só as falhas; ver
  /// [`NotificationsSettings::schedule_ran_success`]).
  ScheduleRan,
  /// Macro iniciada por um atalho global terminou (ver [`MacroOrigin`]).
  MacroFinished,
}

/// Interruptor de cada [`NotificationKind`] (só valem com `enabled`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationKinds {
  pub tv_power: bool,
  pub parental_limit: bool,
  pub sleep_timer: bool,
  pub program_start: bool,
  pub schedule_ran: bool,
  pub macro_finished: bool,
}

impl Default for NotificationKinds {
  fn default() -> Self {
    Self {
      tv_power: true,
      parental_limit: true,
      sleep_timer: true,
      program_start: false,
      schedule_ran: true,
      macro_finished: false,
    }
  }
}

impl NotificationKinds {
  pub fn get(&self, kind: NotificationKind) -> bool {
    match kind {
      NotificationKind::TvPower => self.tv_power,
      NotificationKind::ParentalLimit => self.parental_limit,
      NotificationKind::SleepTimer => self.sleep_timer,
      NotificationKind::ProgramStart => self.program_start,
      NotificationKind::ScheduleRan => self.schedule_ran,
      NotificationKind::MacroFinished => self.macro_finished,
    }
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationsSettings {
  /// Liga a funcionalidade (padrão: desligada).
  pub enabled: bool,
  pub kinds: NotificationKinds,
  /// [`NotificationKind::ScheduleRan`] também quando a execução dá certo
  /// (padrão: só as falhas).
  pub schedule_ran_success: bool,
}

impl NotificationsSettings {
  /// Decide se uma notificação do tipo `kind` deve ser mostrada.
  pub fn allows(&self, kind: NotificationKind) -> bool {
    self.enabled && self.kinds.get(kind)
  }

  /// Execução de agendamento: só as automáticas (o "Testar agora" já mostra o
  /// resultado na janela) e, se deu certo, só com `schedule_ran_success`.
  pub fn wants_schedule_run(&self, manual: bool, ok: bool) -> bool {
    !manual && self.allows(NotificationKind::ScheduleRan) && (!ok || self.schedule_ran_success)
  }

  /// Fim de macro: só as iniciadas por atalho global (a janela pode estar
  /// escondida). As da interface já mostram um aviso na janela; as de
  /// agendamentos são avisadas por [`NotificationKind::ScheduleRan`] (sem
  /// notificação dupla).
  pub fn wants_macro_finished(&self, origin: MacroOrigin) -> bool {
    origin == MacroOrigin::Shortcut && self.allows(NotificationKind::MacroFinished)
  }

  /// O monitor em segundo plano só roda se algum tipo dele estiver ligado.
  pub fn wants_monitor(&self) -> bool {
    self.allows(NotificationKind::TvPower) || self.allows(NotificationKind::ProgramStart)
  }
}

// ---------------------------------------------------------------------------
// Envio
// ---------------------------------------------------------------------------

/// Mostra o toast, sem conferir as configurações.
fn show<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str) -> Result<(), String> {
  app
    .notification()
    .builder()
    .title(title)
    .body(body)
    .show()
    .map_err(|e| e.to_string())
}

/// Mostra uma notificação do tipo `kind`, se as configurações permitirem
/// (funcionalidade ligada e o tipo também). Falhas só vão para o log.
pub fn notify(app: &AppHandle, kind: NotificationKind, title: String, body: String) {
  let Some(state) = app.try_state::<SettingsState>() else {
    return;
  };
  if !state.get().notifications.allows(kind) {
    return;
  }
  log::debug!("notificação ({kind:?}): {title}");
  if let Err(e) = show(app, &title, &body) {
    log::warn!("falha ao mostrar a notificação: {e}");
  }
}

fn lang(app: &AppHandle) -> Lang {
  app
    .try_state::<SettingsState>()
    .map(|s| s.lang())
    .unwrap_or_default()
}

/// [parental] limite diário atingido (chamado onde `parental-limit-reached` é emitido).
pub fn parental_limit(app: &AppHandle, device_name: &str, app_name: &str) {
  let lang = lang(app);
  notify(
    app,
    NotificationKind::ParentalLimit,
    Msg::NotifyParentalLimitTitle.tr(lang),
    Msg::NotifyParentalLimitBody(app_name.into(), device_name.into()).tr(lang),
  );
}

/// [sleepTimer] aviso antes de disparar (chamado onde `sleep-timer-warning` é emitido).
pub fn sleep_timer_warning(app: &AppHandle, device_name: &str, seconds_left: u64) {
  let lang = lang(app);
  notify(
    app,
    NotificationKind::SleepTimer,
    Msg::NotifySleepTimerTitle.tr(lang),
    Msg::NotifySleepTimerWarning(device_name.into(), format_secs(seconds_left)).tr(lang),
  );
}

/// [sleepTimer] o timer disparou (chamado onde `sleep-timer-fired` é emitido).
pub fn sleep_timer_fired(app: &AppHandle, device_name: &str, action: KeyAction, ok: bool) {
  let lang = lang(app);
  let device = device_name.to_string();
  let body = match (ok, action) {
    (false, _) => Msg::NotifySleepTimerFailed(device),
    (true, KeyAction::PowerOff) => Msg::NotifySleepTimerPowerOff(device),
    (true, KeyAction::Home) => Msg::NotifySleepTimerHome(device),
  };
  notify(
    app,
    NotificationKind::SleepTimer,
    Msg::NotifySleepTimerTitle.tr(lang),
    body.tr(lang),
  );
}

/// [schedules] resultado de uma execução (chamado em `schedules::report_run`).
pub fn schedule_ran(app: &AppHandle, run: &crate::schedules::ScheduleRun) {
  let Some(state) = app.try_state::<SettingsState>() else {
    return;
  };
  if !state
    .get()
    .notifications
    .wants_schedule_run(run.manual, run.ok)
  {
    return;
  }
  let lang = lang(app);
  let device = run.device_name.clone();
  let (title, body) = match &run.error {
    None => (
      Msg::NotifyScheduleOkTitle(run.rule_name.clone()),
      Msg::NotifyScheduleOkBody(device),
    ),
    Some(e) => (
      Msg::NotifyScheduleFailedTitle(run.rule_name.clone()),
      Msg::NotifyScheduleFailedBody(device, e.clone()),
    ),
  };
  notify(
    app,
    NotificationKind::ScheduleRan,
    title.tr(lang),
    body.tr(lang),
  );
}

/// [macros] fim de uma macro (chamado onde `macro-finished` é emitido).
/// `error`: texto já traduzido, quando falhou.
pub fn macro_finished(
  app: &AppHandle,
  origin: MacroOrigin,
  macro_name: &str,
  device_name: &str,
  cancelled: bool,
  error: Option<&str>,
) {
  let Some(state) = app.try_state::<SettingsState>() else {
    return;
  };
  if !state.get().notifications.wants_macro_finished(origin) {
    return;
  }
  let lang = lang(app);
  let (m, d) = (macro_name.to_string(), device_name.to_string());
  let (title, body) = match (cancelled, error) {
    (true, _) => (Msg::NotifyMacroCancelledTitle, Msg::NotifyMacroBody(m, d)),
    (false, Some(e)) => (
      Msg::NotifyMacroFailedTitle,
      Msg::NotifyMacroFailedBody(m, d, e.to_string()),
    ),
    (false, None) => (Msg::NotifyMacroOkTitle, Msg::NotifyMacroBody(m, d)),
  };
  notify(
    app,
    NotificationKind::MacroFinished,
    title.tr(lang),
    body.tr(lang),
  );
}

/// "45 s", "2 min", "1 min 30 s".
pub fn format_secs(secs: u64) -> String {
  match (secs / 60, secs % 60) {
    (0, s) => format!("{s} s"),
    (m, 0) => format!("{m} min"),
    (m, s) => format!("{m} min {s} s"),
  }
}

// ---------------------------------------------------------------------------
// Detecção de transições (puras, testáveis)
// ---------------------------------------------------------------------------

/// Uma leitura do estado de energia de uma TV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerObs {
  On,
  /// Em espera (`DisplayOff`, `Ready`...) ou fora da rede.
  Off,
  /// Não deu para saber (ex.: controle por apps limitado): ignorada.
  Unknown,
}

impl PowerObs {
  /// Converte o resultado do `device-info` numa leitura.
  pub fn from_result(result: Result<&str, &EcpError>) -> Self {
    match result {
      Ok("PowerOn") => PowerObs::On,
      Ok("") => PowerObs::Unknown,
      Ok(_) => PowerObs::Off,
      Err(EcpError::Unreachable) => PowerObs::Off,
      Err(_) => PowerObs::Unknown,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
  TurnedOn,
  TurnedOff,
}

/// Estado de energia de uma TV. A primeira leitura (ao abrir o app ou ligar
/// o monitor) só define o estado, sem avisar; "desligou" exige
/// [`OFF_CONFIRMATIONS`] leituras seguidas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PowerTracker {
  /// `None` até a primeira leitura confirmada.
  on: Option<bool>,
  off_streak: u8,
}

impl PowerTracker {
  pub fn observe(&mut self, obs: PowerObs) -> Option<PowerEvent> {
    match obs {
      PowerObs::Unknown => None,
      PowerObs::On => {
        self.off_streak = 0;
        let was = self.on.replace(true);
        (was == Some(false)).then_some(PowerEvent::TurnedOn)
      }
      PowerObs::Off => {
        self.off_streak = self.off_streak.saturating_add(1);
        if self.off_streak < OFF_CONFIRMATIONS {
          return None;
        }
        let was = self.on.replace(false);
        (was == Some(true)).then_some(PowerEvent::TurnedOff)
      }
    }
  }
}

/// Programa que começou: (título, canal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramStarted {
  pub title: String,
  pub channel: String,
}

/// Programa no ar numa TV. A primeira leitura, a troca de canal e a volta ao
/// sintonizador só definem a base, sem avisar: só avisa quando o título muda
/// no mesmo canal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramTracker {
  /// (número do canal, título do programa).
  last: Option<(String, Option<String>)>,
}

impl ProgramTracker {
  /// `channel`: canal sintonizado, ou `None` fora da TV ao vivo.
  pub fn observe(&mut self, channel: Option<&ActiveTvChannel>) -> Option<ProgramStarted> {
    let Some(ch) = channel else {
      self.last = None;
      return None;
    };
    let title = ch
      .program_title
      .as_deref()
      .map(str::trim)
      .filter(|t| !t.is_empty())
      .map(str::to_string);
    let prev = self.last.replace((ch.number.clone(), title.clone()));
    match (prev, title) {
      (Some((number, Some(old))), Some(new)) if number == ch.number && old != new => {
        Some(ProgramStarted {
          title: new,
          channel: if ch.name.trim().is_empty() {
            ch.number.clone()
          } else {
            ch.name.trim().to_string()
          },
        })
      }
      _ => None,
    }
  }
}

// ---------------------------------------------------------------------------
// Monitor em segundo plano
// ---------------------------------------------------------------------------

/// Estado gerenciado: a tarefa do monitor, se rodando.
#[derive(Default)]
pub struct NotificationsState {
  task: Mutex<Option<JoinHandle<()>>>,
}

/// TVs conhecidas com IP válido: (serial, nome, ip).
fn tv_targets(app: &AppHandle) -> Vec<(String, String, Ipv4Addr)> {
  app
    .state::<KnownDevices>()
    .list(app)
    .unwrap_or_default()
    .into_iter()
    .filter(|d| d.is_tv)
    .map(|d| crate::devices::aliased(app, d)) // [devices] nome exibido
    .filter_map(|d| {
      ecp::validate_ip(&d.last_ip)
        .ok()
        .map(|ip| (d.serial, d.name, ip))
    })
    .collect()
}

async fn check_power(app: &AppHandle, trackers: &mut HashMap<String, PowerTracker>) {
  let targets = tv_targets(app);
  let results =
    futures::future::join_all(targets.iter().map(|(_, _, ip)| ecp::device_info(*ip))).await;
  let lang = lang(app);
  for ((serial, name, _), result) in targets.iter().zip(results) {
    let obs = PowerObs::from_result(result.as_ref().map(|d| d.power_mode.as_str()));
    let event = trackers.entry(serial.clone()).or_default().observe(obs);
    let (title, body) = match event {
      Some(PowerEvent::TurnedOn) => (Msg::NotifyTvOnTitle, Msg::NotifyTvOnBody(name.clone())),
      Some(PowerEvent::TurnedOff) => (Msg::NotifyTvOffTitle, Msg::NotifyTvOffBody(name.clone())),
      None => continue,
    };
    notify(
      app,
      NotificationKind::TvPower,
      title.tr(lang),
      body.tr(lang),
    );
  }
}

/// Canal da TV ao vivo: `Ok(None)` fora do sintonizador.
async fn live_channel(ip: Ipv4Addr) -> Result<Option<ActiveTvChannel>, EcpError> {
  let active = ecp::active_app(ip).await?;
  if active.is_none_or(|a| a.id != LIVE_TV_APP_ID) {
    return Ok(None);
  }
  ecp::active_tv_channel(ip).await
}

async fn check_programs(app: &AppHandle, trackers: &mut HashMap<String, ProgramTracker>) {
  let targets = tv_targets(app);
  let results = futures::future::join_all(targets.iter().map(|(_, _, ip)| live_channel(*ip))).await;
  let lang = lang(app);
  for ((serial, name, _), result) in targets.iter().zip(results) {
    // Sem resposta: mantém a base (a TV pode voltar no mesmo programa).
    let Ok(channel) = result else { continue };
    let tracker = trackers.entry(serial.clone()).or_default();
    if let Some(p) = tracker.observe(channel.as_ref()) {
      notify(
        app,
        NotificationKind::ProgramStart,
        name.clone(),
        Msg::NotifyProgramStarted(p.title, p.channel).tr(lang),
      );
    }
  }
}

async fn monitor(app: AppHandle) {
  let mut power: HashMap<String, PowerTracker> = HashMap::new();
  let mut programs: HashMap<String, ProgramTracker> = HashMap::new();
  let mut interval = tokio::time::interval(TICK);
  interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
  let mut n: u64 = 0;
  loop {
    interval.tick().await;
    let cfg = app.state::<SettingsState>().get().notifications;
    // Tipo desligado: esquece o estado, para religar sem avisos velhos.
    if cfg.allows(NotificationKind::TvPower) {
      check_power(&app, &mut power).await;
    } else {
      power.clear();
    }
    if !cfg.allows(NotificationKind::ProgramStart) {
      programs.clear();
    } else if n.is_multiple_of(PROGRAM_EVERY) {
      check_programs(&app, &mut programs).await;
    }
    n = n.wrapping_add(1);
  }
}

fn start(app: &AppHandle) {
  let state = app.state::<NotificationsState>();
  let Ok(mut task) = state.task.lock() else {
    return;
  };
  if task.is_none() {
    *task = Some(tauri::async_runtime::spawn(monitor(app.clone())));
  }
}

fn stop(app: &AppHandle) {
  let state = app.state::<NotificationsState>();
  if let Some(task) = state.task.lock().ok().and_then(|mut t| t.take()) {
    task.abort();
  }
}

// ---------------------------------------------------------------------------
// Integração com o app
// ---------------------------------------------------------------------------

/// Plugin do Tauri (registrado no `Builder`).
pub fn plugin<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
  tauri_plugin_notification::init()
}

/// Registra o estado, o clique (traz a janela para a frente) e inicia o
/// monitor se preciso (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(NotificationsState::default());
  let handle = app.clone();
  let registered = app.notification().on_action(move |action| {
    if action.action_id() == "tap" {
      crate::tray::show_main_window(&handle);
    }
  });
  if let Err(e) = registered {
    log::warn!("notificações: falha ao registrar o clique: {e}");
  }
  if app
    .state::<SettingsState>()
    .get()
    .notifications
    .wants_monitor()
  {
    start(app);
  }
}

pub fn on_settings_changed(
  app: &AppHandle,
  old: &NotificationsSettings,
  new: &NotificationsSettings,
) {
  match (old.wants_monitor(), new.wants_monitor()) {
    (false, true) => start(app),
    (true, false) => stop(app),
    _ => {}
  }
}

/// Mostra uma notificação de teste (mesmo com a funcionalidade desligada).
#[tauri::command]
pub fn send_test_notification(
  app: AppHandle,
  settings: State<'_, SettingsState>,
) -> Result<(), String> {
  let lang = settings.lang();
  show(
    &app,
    &Msg::NotifyTestTitle.tr(lang),
    &Msg::NotifyTestBody.tr(lang),
  )
  .map_err(Msg::NotificationFailed)
  .tr_err(lang)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn defaults_off_with_kinds() {
    let s = NotificationsSettings::default();
    assert!(!s.enabled);
    assert!(s.kinds.tv_power && s.kinds.parental_limit && s.kinds.sleep_timer);
    assert!(!s.kinds.program_start);
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(
      v,
      json!({
        "enabled": false,
        "kinds": {
          "tvPower": true, "parentalLimit": true, "sleepTimer": true, "programStart": false,
          "scheduleRan": true, "macroFinished": false
        },
        "scheduleRanSuccess": false
      })
    );
  }

  #[test]
  fn partial_json_keeps_defaults() {
    let s: NotificationsSettings = serde_json::from_value(
      json!({ "enabled": true, "kinds": { "programStart": true, "future": 1 } }),
    )
    .unwrap();
    assert!(s.enabled);
    assert!(s.kinds.program_start && s.kinds.tv_power);
    // Tipo errado é recusado (o `update_settings` devolve erro).
    assert!(serde_json::from_value::<NotificationsSettings>(json!({ "enabled": "yes" })).is_err());
  }

  #[test]
  fn settings_patch_round_trip() {
    use crate::settings::{Settings, apply_patch};
    let cur = Settings::default();
    assert!(!cur.notifications.enabled);
    let next = apply_patch(
      &cur,
      json!({ "notifications": { "enabled": true, "kinds": { "tvPower": false } } }),
    )
    .unwrap();
    assert!(next.notifications.enabled);
    assert!(!next.notifications.kinds.tv_power);
    assert!(next.notifications.kinds.sleep_timer);
    assert!(
      apply_patch(
        &cur,
        json!({ "notifications": { "kinds": { "tvPower": 3 } } })
      )
      .is_err()
    );
  }

  #[test]
  fn gating() {
    let mut s = NotificationsSettings::default();
    let all = [
      NotificationKind::TvPower,
      NotificationKind::ParentalLimit,
      NotificationKind::SleepTimer,
      NotificationKind::ProgramStart,
      NotificationKind::ScheduleRan,
      NotificationKind::MacroFinished,
    ];
    // Desligada: nada passa, nem o monitor roda.
    assert!(all.iter().all(|k| !s.allows(*k)));
    assert!(!s.wants_monitor());
    s.enabled = true;
    assert!(s.allows(NotificationKind::TvPower));
    assert!(s.allows(NotificationKind::ParentalLimit));
    assert!(s.allows(NotificationKind::SleepTimer));
    assert!(!s.allows(NotificationKind::ProgramStart));
    assert!(s.wants_monitor());
    s.kinds.tv_power = false;
    assert!(!s.allows(NotificationKind::TvPower));
    assert!(!s.wants_monitor());
    s.kinds.program_start = true;
    assert!(s.wants_monitor());
  }

  #[test]
  fn older_settings_get_the_new_kinds() {
    // settings.json de antes dos tipos de agendamento/macro.
    let s: NotificationsSettings = serde_json::from_value(json!({
      "enabled": true,
      "kinds": { "tvPower": false, "parentalLimit": true, "sleepTimer": true, "programStart": false }
    }))
    .unwrap();
    assert!(s.kinds.schedule_ran);
    assert!(!s.kinds.macro_finished);
    assert!(!s.schedule_ran_success);
  }

  #[test]
  fn schedule_run_gating() {
    let mut s = NotificationsSettings::default();
    // Funcionalidade desligada: nada.
    assert!(!s.wants_schedule_run(false, false));
    s.enabled = true;
    // Padrão: só falhas automáticas.
    assert!(s.wants_schedule_run(false, false));
    assert!(!s.wants_schedule_run(false, true));
    // "Testar agora" nunca notifica.
    assert!(!s.wants_schedule_run(true, false));
    assert!(!s.wants_schedule_run(true, true));
    // "Também quando der certo".
    s.schedule_ran_success = true;
    assert!(s.wants_schedule_run(false, true));
    assert!(!s.wants_schedule_run(true, true));
    // Tipo desligado.
    s.kinds.schedule_ran = false;
    assert!(!s.wants_schedule_run(false, false));
    assert!(!s.wants_schedule_run(false, true));
  }

  #[test]
  fn macro_finished_gating() {
    let mut s = NotificationsSettings {
      enabled: true,
      ..Default::default()
    };
    // Tipo desligado por padrão.
    assert!(!s.wants_macro_finished(MacroOrigin::Shortcut));
    s.kinds.macro_finished = true;
    assert!(s.wants_macro_finished(MacroOrigin::Shortcut));
    // Interface e agendamentos não notificam por aqui.
    assert!(!s.wants_macro_finished(MacroOrigin::Ui));
    assert!(!s.wants_macro_finished(MacroOrigin::Schedule));
    s.enabled = false;
    assert!(!s.wants_macro_finished(MacroOrigin::Shortcut));
  }

  #[test]
  fn schedule_and_macro_messages() {
    assert_eq!(
      Msg::NotifyScheduleFailedTitle("Manhã".into()).tr(Lang::PtBr),
      "Agendamento falhou: Manhã"
    );
    assert_eq!(
      Msg::NotifyScheduleOkBody("Sala".into()).tr(Lang::En),
      "Sala: done."
    );
    assert_eq!(
      Msg::NotifyMacroFailedBody("Netflix".into(), "Sala".into(), "Passo 2: x".into())
        .tr(Lang::PtBr),
      "Netflix em Sala: Passo 2: x"
    );
    assert_eq!(Msg::NotifyMacroOkTitle.tr(Lang::En), "Macro finished");
  }

  #[test]
  fn power_obs_from_device_info() {
    assert_eq!(PowerObs::from_result(Ok("PowerOn")), PowerObs::On);
    assert_eq!(PowerObs::from_result(Ok("DisplayOff")), PowerObs::Off);
    assert_eq!(PowerObs::from_result(Ok("Ready")), PowerObs::Off);
    assert_eq!(PowerObs::from_result(Ok("")), PowerObs::Unknown);
    assert_eq!(
      PowerObs::from_result(Err(&EcpError::Unreachable)),
      PowerObs::Off
    );
    assert_eq!(
      PowerObs::from_result(Err(&EcpError::Forbidden)),
      PowerObs::Unknown
    );
  }

  #[test]
  fn power_transitions_with_debounce() {
    use PowerObs::*;
    let mut t = PowerTracker::default();
    // Primeira leitura (abertura do app): sem aviso.
    assert_eq!(t.observe(On), None);
    assert_eq!(t.observe(On), None);
    // Um soluço de rede não avisa; a volta também não.
    assert_eq!(t.observe(Off), None);
    assert_eq!(t.observe(On), None);
    // Leituras desconhecidas não contam nem zeram.
    assert_eq!(t.observe(Off), None);
    assert_eq!(t.observe(Unknown), None);
    assert_eq!(t.observe(Off), Some(PowerEvent::TurnedOff));
    assert_eq!(t.observe(Off), None);
    // Ligou: avisa na hora (uma vez).
    assert_eq!(t.observe(On), Some(PowerEvent::TurnedOn));
    assert_eq!(t.observe(On), None);
  }

  #[test]
  fn power_startup_off_needs_confirmation() {
    use PowerObs::*;
    // Abre com a TV desligada: sem aviso; ao ligar, avisa.
    let mut t = PowerTracker::default();
    assert_eq!(t.observe(Off), None);
    assert_eq!(t.observe(Off), None);
    assert_eq!(t.observe(On), Some(PowerEvent::TurnedOn));
    // Falha só na primeira leitura e a TV estava ligada: nenhum aviso.
    let mut t = PowerTracker::default();
    assert_eq!(t.observe(Off), None);
    assert_eq!(t.observe(On), None);
    assert_eq!(t.observe(On), None);
  }

  fn ch(number: &str, name: &str, title: Option<&str>) -> ActiveTvChannel {
    ActiveTvChannel {
      number: number.into(),
      name: name.into(),
      program_title: title.map(Into::into),
      program_description: None,
      program_rating: None,
      signal_quality: None,
    }
  }

  #[test]
  fn program_change_detection() {
    let mut t = ProgramTracker::default();
    // Primeira leitura: base.
    assert_eq!(t.observe(Some(&ch("5.1", "Globo", Some("Jornal")))), None);
    assert_eq!(t.observe(Some(&ch("5.1", "Globo", Some("Jornal")))), None);
    // Mudou o programa no mesmo canal: avisa.
    assert_eq!(
      t.observe(Some(&ch("5.1", "Globo", Some("Novela")))),
      Some(ProgramStarted {
        title: "Novela".into(),
        channel: "Globo".into()
      })
    );
    // Troca de canal pelo usuário: não avisa.
    assert_eq!(t.observe(Some(&ch("7.1", "", Some("Filme")))), None);
    // Canal sem nome: usa o número.
    assert_eq!(
      t.observe(Some(&ch("7.1", "", Some("Esporte")))),
      Some(ProgramStarted {
        title: "Esporte".into(),
        channel: "7.1".into()
      })
    );
    // Sem guia (título vazio) e depois com título: não avisa.
    assert_eq!(t.observe(Some(&ch("7.1", "", Some("  ")))), None);
    assert_eq!(t.observe(Some(&ch("7.1", "", Some("Esporte 2")))), None);
    // Saiu do sintonizador e voltou: base nova, sem aviso.
    assert_eq!(t.observe(None), None);
    assert_eq!(t.observe(Some(&ch("7.1", "", Some("Outro")))), None);
  }

  #[test]
  fn duration_format() {
    assert_eq!(format_secs(45), "45 s");
    assert_eq!(format_secs(120), "2 min");
    assert_eq!(format_secs(90), "1 min 30 s");
  }

  #[test]
  fn messages_in_both_languages() {
    assert_eq!(Msg::NotifyTvOnTitle.tr(Lang::PtBr), "TV ligou");
    assert_eq!(Msg::NotifyTvOffTitle.tr(Lang::En), "TV turned off");
    assert_eq!(
      Msg::NotifyProgramStarted("Novela".into(), "Globo".into()).tr(Lang::PtBr),
      "Começou: Novela (Globo)"
    );
    assert_eq!(
      Msg::NotifyProgramStarted("News".into(), "5.1".into()).tr(Lang::En),
      "Started: News (5.1)"
    );
  }
}
