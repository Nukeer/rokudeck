//! Agendamentos: ligar, desligar, ir para o início, abrir um app ou
//! sintonizar um canal em horários fixos (hora local + dias da semana).
//!
//! - Desativado por padrão (`schedules.enabled`); cada regra tem o seu
//!   próprio `enabled`. Regra com `serial = "*"` vale para todos os
//!   dispositivos conhecidos (para "sintonizar canal", só as TVs).
//! - Uma tarefa tokio acorda a cada virada de minuto (no máximo a cada 30 s),
//!   sempre recalculando pelo relógio de parede: não acumula atraso e percebe
//!   mudanças de horário e a volta da hibernação/suspensão.
//! - **Nunca executa retroativamente**: horários que passaram com o app
//!   fechado ou com o PC em espera são ignorados. A única tolerância é de
//!   [`GRACE_MINUTES`] minutos: se o PC volta da suspensão (ou a tarefa
//!   atrasou) logo depois do horário, a regra dos últimos 2 minutos ainda
//!   roda. Ao abrir o app (ou ativar a funcionalidade), só o minuto atual
//!   conta.
//! - Sem execução dupla: cada regra lembra o minuto (data + hora) em que
//!   rodou pela última vez — vale também se o relógio voltar (horário de
//!   verão, ajuste manual).
//! - Sequências (ex.: ligar e depois abrir um app) = duas regras com um
//!   minuto de diferença, ou a ação "executar macro" ([`ScheduleAction::RunMacro`],
//!   via `macros::run_macro`; a macro precisa existir na hora de rodar).
//! - Só funciona enquanto o RokuDeck está aberto (na bandeja) e o PC ligado.
//!
//! Ponto único de execução de uma ação: [`execute_action`]. Ponto único de
//! relato do resultado (log, histórico, evento, notificação): [`report_run`].
//!
//! Comandos: `run_schedule_now`, `get_schedule_history`,
//! `get_next_schedule_runs`. Evento: `schedule-ran` ([`ScheduleRun`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::ecp::{self, EcpError};
use crate::i18n::{Lang, Msg};
use crate::known::{KnownDevice, KnownDevices};
use crate::settings::SettingsState;

pub const RAN_EVENT: &str = "schedule-ran";

/// Regra que vale para todos os dispositivos conhecidos.
pub const ALL_DEVICES: &str = "*";
pub const MAX_RULES: usize = 50;
pub const MAX_NAME_CHARS: usize = 60;
/// Minutos de tolerância depois de uma pausa (suspensão, atraso da tarefa).
pub const GRACE_MINUTES: i64 = 2;
/// Execuções guardadas no histórico (só em memória).
const HISTORY_LEN: usize = 20;
/// Quantas próximas execuções `get_next_schedule_runs` devolve.
const NEXT_RUNS_LIMIT: usize = 5;
/// `PowerOn`: a TV demora para subir depois do Wake-on-LAN; tenta por ~20 s.
const POWER_ON_ATTEMPTS: u32 = 6;
const POWER_ON_DELAY: Duration = Duration::from_millis(3500);
/// Demais ações: uma nova tentativa curta.
const RETRY_ATTEMPTS: u32 = 2;
const RETRY_DELAY: Duration = Duration::from_secs(2);

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

/// O que um agendamento faz. JSON: `{ "kind": "powerOn" }`,
/// `{ "kind": "launchApp", "appId": "12", "appName": "Netflix" }`,
/// `{ "kind": "tuneChannel", "channel": "5.1" }`,
/// `{ "kind": "runMacro", "macroId": "m1", "macroName": "Netflix" }`...
///
/// Novas ações entram aqui e num braço de [`execute_with`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(
  tag = "kind",
  rename_all = "camelCase",
  rename_all_fields = "camelCase"
)]
pub enum ScheduleAction {
  /// Wake-on-LAN + tecla `PowerOn` (repetida enquanto a TV liga).
  #[default]
  PowerOn,
  PowerOff,
  Home,
  LaunchApp {
    app_id: String,
    #[serde(default)]
    app_name: String,
  },
  /// Só em TVs (Roku TV com sintonizador).
  TuneChannel {
    channel: String,
  },
  /// Executa uma macro (até o fim). `macro_name` é só para exibição e para a
  /// mensagem de erro se a macro tiver sido excluída.
  RunMacro {
    macro_id: String,
    #[serde(default)]
    macro_name: String,
  },
}

impl ScheduleAction {
  /// Descrição curta para o log.
  pub fn describe(&self) -> String {
    match self {
      ScheduleAction::PowerOn => "ligar".into(),
      ScheduleAction::PowerOff => "desligar".into(),
      ScheduleAction::Home => "início".into(),
      ScheduleAction::LaunchApp { app_id, app_name } if app_name.is_empty() => {
        format!("abrir app {app_id}")
      }
      ScheduleAction::LaunchApp { app_id, app_name } => format!("abrir app {app_name} ({app_id})"),
      ScheduleAction::TuneChannel { channel } => format!("canal {channel}"),
      ScheduleAction::RunMacro {
        macro_id,
        macro_name,
      } => format!("macro {macro_name} ({macro_id})"),
    }
  }

  fn needs_tv(&self) -> bool {
    matches!(self, ScheduleAction::TuneChannel { .. })
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScheduleRule {
  pub id: String,
  pub name: String,
  pub enabled: bool,
  /// Serial de um dispositivo conhecido, ou `"*"` para todos.
  pub serial: String,
  /// "HH:MM", hora local.
  pub time: String,
  /// Dias da semana: 0 = domingo … 6 = sábado (ao menos um).
  pub days: Vec<u8>,
  pub action: ScheduleAction,
}

impl Default for ScheduleRule {
  fn default() -> Self {
    Self {
      id: String::new(),
      name: String::new(),
      enabled: true,
      serial: ALL_DEVICES.to_string(),
      time: "07:00".into(),
      days: (0..=6).collect(),
      action: ScheduleAction::PowerOn,
    }
  }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScheduleSettings {
  pub enabled: bool,
  pub rules: Vec<ScheduleRule>,
}

impl ScheduleSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.rules.len() > MAX_RULES {
      return Err(Msg::ScheduleTooManyRules(MAX_RULES));
    }
    let mut ids = HashSet::new();
    for r in &self.rules {
      let label = rule_label(r);
      let id_ok = !r.id.is_empty() && r.id.len() <= 64 && ids.insert(r.id.as_str());
      let serial_ok = r.serial == ALL_DEVICES
        || (!r.serial.is_empty()
          && r.serial.len() <= 64
          && r
            .serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
      let name_ok =
        r.name.chars().count() <= MAX_NAME_CHARS && !r.name.chars().any(char::is_control);
      if !id_ok || !serial_ok || !name_ok {
        return Err(Msg::ScheduleInvalidRule(label));
      }
      if parse_time(&r.time).is_none() {
        return Err(Msg::ScheduleInvalidTime(r.time.chars().take(16).collect()));
      }
      if r.days.is_empty() {
        return Err(Msg::ScheduleNoDays(label));
      }
      if r.days.len() > 7 || r.days.iter().any(|d| *d > 6) {
        return Err(Msg::ScheduleInvalidRule(label));
      }
      match &r.action {
        ScheduleAction::LaunchApp { app_id, app_name } => {
          ecp::validate_app_id(app_id)?;
          if app_name.chars().count() > 100 {
            return Err(Msg::ScheduleInvalidRule(label));
          }
        }
        ScheduleAction::TuneChannel { channel } => ecp::validate_channel(channel)?,
        // A macro em si não é conferida aqui (pode ser excluída depois): na
        // hora de rodar, [`execute_with`] avisa se ela não existe mais.
        ScheduleAction::RunMacro {
          macro_id,
          macro_name,
        } => {
          if !crate::macros::valid_id(macro_id)
            || macro_name.chars().count() > crate::macros::MAX_NAME_CHARS
          {
            return Err(Msg::ScheduleInvalidRule(label));
          }
        }
        ScheduleAction::PowerOn | ScheduleAction::PowerOff | ScheduleAction::Home => {}
      }
    }
    Ok(())
  }
}

/// Nome para mensagens e log (o id, se o nome estiver vazio).
fn rule_label(r: &ScheduleRule) -> String {
  let name = r.name.trim();
  let label = if name.is_empty() { r.id.as_str() } else { name };
  label.chars().take(MAX_NAME_CHARS).collect()
}

// ---------------------------------------------------------------------------
// Horários (funções puras, testáveis: o "agora" local é injetado)
// ---------------------------------------------------------------------------

/// "HH:MM" (exatamente dois dígitos cada) → (hora, minuto).
pub fn parse_time(s: &str) -> Option<(u32, u32)> {
  let b = s.as_bytes();
  if b.len() != 5 || b[2] != b':' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
    return None;
  }
  let h = u32::from(b[0] - b'0') * 10 + u32::from(b[1] - b'0');
  let m = u32::from(b[3] - b'0') * 10 + u32::from(b[4] - b'0');
  (h < 24 && m < 60).then_some((h, m))
}

/// 0 = domingo … 6 = sábado.
pub fn weekday_index(date: NaiveDate) -> u8 {
  date.weekday().num_days_from_sunday() as u8
}

/// Zera segundos e frações.
pub fn truncate_minute(t: NaiveDateTime) -> NaiveDateTime {
  t.with_second(0)
    .and_then(|t| t.with_nanosecond(0))
    .unwrap_or(t)
}

/// A regra (ativa) cai neste minuto local?
pub fn rule_due(rule: &ScheduleRule, minute: NaiveDateTime) -> bool {
  rule.enabled
    && parse_time(&rule.time) == Some((minute.hour(), minute.minute()))
    && rule.days.contains(&weekday_index(minute.date()))
}

/// Minutos a verificar agora, dado o último minuto verificado:
/// - primeira verificação (app aberto, funcionalidade ativada): só o atual;
/// - mesmo minuto: nenhum;
/// - relógio voltou: só o atual (a deduplicação evita repetir);
/// - avançou: os minutos desde o último, limitados aos [`GRACE_MINUTES`]
///   anteriores ao atual (nada retroativo depois de uma pausa longa).
pub fn minutes_to_check(prev: Option<NaiveDateTime>, now: NaiveDateTime) -> Vec<NaiveDateTime> {
  match prev {
    Some(p) if p == now => Vec::new(),
    Some(p) if p < now => {
      let mut m = (p + TimeDelta::minutes(1)).max(now - TimeDelta::minutes(GRACE_MINUTES));
      let mut out = Vec::new();
      while m <= now {
        out.push(m);
        m += TimeDelta::minutes(1);
      }
      out
    }
    _ => vec![now],
  }
}

/// Estado do agendador entre verificações.
#[derive(Debug, Default)]
pub struct Tracker {
  last_checked: Option<NaiveDateTime>,
  /// Regra → minuto (data + hora) da última execução automática.
  last_runs: HashMap<String, NaiveDateTime>,
}

impl Tracker {
  /// Esquece o último minuto verificado (ao iniciar a tarefa): a próxima
  /// verificação só considera o minuto atual.
  pub fn restart(&mut self) {
    self.last_checked = None;
  }

  /// Regras a executar agora (`now` = hora local) e marca-as como executadas.
  pub fn due(&mut self, rules: &[ScheduleRule], now: NaiveDateTime) -> Vec<ScheduleRule> {
    let now = truncate_minute(now);
    if let Some(prev) = self.last_checked
      && now - prev > TimeDelta::minutes(GRACE_MINUTES + 1)
    {
      log::info!(
        "agendamentos: o relógio pulou de {prev} para {now} (PC em espera?); horários nesse intervalo não são executados"
      );
    }
    let minutes = minutes_to_check(self.last_checked, now);
    self.last_checked = Some(now);
    let mut out = Vec::new();
    for m in minutes {
      for r in rules {
        if rule_due(r, m) && self.last_runs.get(&r.id) != Some(&m) {
          self.last_runs.insert(r.id.clone(), m);
          out.push(r.clone());
        }
      }
    }
    self
      .last_runs
      .retain(|id, _| rules.iter().any(|r| &r.id == id));
    out
  }
}

/// Próximas execuções (até `limit`, em ordem) estritamente depois de `now`.
pub fn next_runs(
  rules: &[ScheduleRule],
  now: NaiveDateTime,
  limit: usize,
) -> Vec<(&ScheduleRule, NaiveDateTime)> {
  let mut out = Vec::new();
  for r in rules.iter().filter(|r| r.enabled) {
    let Some(time) = parse_time(&r.time).and_then(|(h, m)| NaiveTime::from_hms_opt(h, m, 0)) else {
      continue;
    };
    let mut found = 0;
    for d in 0..=(7 * limit as i64) {
      let date = now.date() + TimeDelta::days(d);
      let at = date.and_time(time);
      if at > now && r.days.contains(&weekday_index(date)) {
        out.push((r, at));
        found += 1;
        if found >= limit {
          break;
        }
      }
    }
  }
  out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.name.cmp(&b.0.name)));
  out.truncate(limit);
  out
}

/// Dispositivos a que a regra se aplica.
pub fn targets<'a>(rule: &ScheduleRule, devices: &'a [KnownDevice]) -> Vec<&'a KnownDevice> {
  if rule.serial == ALL_DEVICES {
    devices
      .iter()
      .filter(|d| d.is_tv || !rule.action.needs_tv())
      .collect()
  } else {
    devices.iter().filter(|d| d.serial == rule.serial).collect()
  }
}

// ---------------------------------------------------------------------------
// Execução
// ---------------------------------------------------------------------------

/// Repete `f` até dar certo (`attempts` vezes, `delay` entre elas). A TV
/// recusando o comando (403) não melhora com novas tentativas.
async fn retry<F, Fut>(attempts: u32, delay: Duration, mut f: F) -> Result<(), EcpError>
where
  F: FnMut() -> Fut,
  Fut: Future<Output = Result<(), EcpError>>,
{
  let mut last = EcpError::Unreachable;
  for i in 0..attempts {
    if i > 0 {
      tokio::time::sleep(delay).await;
    }
    match f().await {
      Ok(()) => return Ok(()),
      Err(EcpError::Forbidden) => return Err(EcpError::Forbidden),
      Err(e) => last = e,
    }
  }
  Err(last)
}

async fn key(ip: Ipv4Addr, key: &'static str) -> Result<(), Msg> {
  retry(RETRY_ATTEMPTS, RETRY_DELAY, || ecp::keypress(ip, key))
    .await
    .map_err(Msg::from)
}

/// Quem executa as macros de [`ScheduleAction::RunMacro`] (o app de verdade,
/// ou um falso nos testes).
pub trait MacroRunner {
  fn run_macro(&self, macro_id: &str, serial: &str)
  -> impl Future<Output = Result<(), Msg>> + Send;
}

impl MacroRunner for AppHandle {
  fn run_macro(
    &self,
    macro_id: &str,
    serial: &str,
  ) -> impl Future<Output = Result<(), Msg>> + Send {
    let (app, macro_id, serial) = (self.clone(), macro_id.to_string(), serial.to_string());
    async move {
      crate::macros::run_macro(
        &app,
        &macro_id,
        &serial,
        crate::macros::MacroOrigin::Schedule,
      )
      .await
    }
  }
}

/// **Ponto único** onde uma ação de agendamento é executada num dispositivo
/// (o IP vem de `last_ip` dos dispositivos conhecidos).
pub async fn execute_action(
  app: &AppHandle,
  device: &KnownDevice,
  action: &ScheduleAction,
) -> Result<(), Msg> {
  execute_with(app, device, action).await
}

/// [`execute_action`] com o executor de macros injetado (testável).
pub async fn execute_with<M: MacroRunner>(
  macros: &M,
  device: &KnownDevice,
  action: &ScheduleAction,
) -> Result<(), Msg> {
  match action {
    ScheduleAction::PowerOn => {
      // Wake-on-LAN (se houver MAC conhecido) e depois PowerOn repetido
      // enquanto a TV liga; TVs em espera rápida respondem só ao PowerOn.
      let wol = crate::commands::send_wake_packets(device).await;
      if let Err(e) = &wol {
        log::info!(
          "agendamento: Wake-on-LAN para {} não enviado: {}",
          device.serial,
          e.tr(Lang::PtBr)
        );
      }
      let ip = ecp::validate_ip(&device.last_ip)?;
      match retry(POWER_ON_ATTEMPTS, POWER_ON_DELAY, || {
        ecp::keypress(ip, "PowerOn")
      })
      .await
      {
        Ok(()) => Ok(()),
        // Sem MAC e sem resposta: a falta do MAC explica melhor.
        Err(EcpError::Unreachable) if matches!(wol, Err(Msg::NoKnownMac(_))) => {
          Err(wol.unwrap_err())
        }
        Err(e) => Err(e.into()),
      }
    }
    ScheduleAction::PowerOff => key(ecp::validate_ip(&device.last_ip)?, "PowerOff").await,
    ScheduleAction::Home => key(ecp::validate_ip(&device.last_ip)?, "Home").await,
    ScheduleAction::LaunchApp { app_id, .. } => {
      ecp::validate_app_id(app_id)?;
      let ip = ecp::validate_ip(&device.last_ip)?;
      retry(RETRY_ATTEMPTS, RETRY_DELAY, || ecp::launch(ip, app_id))
        .await
        .map_err(Msg::from)
    }
    ScheduleAction::TuneChannel { channel } => {
      if !device.is_tv {
        return Err(Msg::ScheduleNotTv(device.name.clone()));
      }
      ecp::validate_channel(channel)?;
      let ip = ecp::validate_ip(&device.last_ip)?;
      retry(RETRY_ATTEMPTS, RETRY_DELAY, || {
        ecp::launch_tv_channel(ip, channel)
      })
      .await
      .map_err(Msg::from)
    }
    // Sem nova tentativa: a macro pode ter executado parte dos passos.
    ScheduleAction::RunMacro {
      macro_id,
      macro_name,
    } => macros
      .run_macro(macro_id, &device.serial)
      .await
      .map_err(|e| match e {
        Msg::MacroNotFound(_) => {
          let name = if macro_name.trim().is_empty() {
            macro_id.clone()
          } else {
            macro_name.trim().to_string()
          };
          Msg::ScheduleMacroMissing(name)
        }
        e => e,
      }),
  }
}

/// Resultado de uma execução (histórico e evento `schedule-ran`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRun {
  pub rule_id: String,
  pub rule_name: String,
  pub serial: String,
  pub device_name: String,
  pub action: ScheduleAction,
  pub ok: bool,
  /// Mensagem no idioma do usuário, quando falhou.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub error: Option<String>,
  /// Unix ms.
  pub at: u64,
  /// `true` quando veio do botão "Testar agora".
  pub manual: bool,
}

/// Próxima execução prevista.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextRun {
  pub rule_id: String,
  pub rule_name: String,
  /// Unix ms.
  pub at: i64,
}

/// **Ponto único** de relato do resultado de uma execução: log, histórico
/// em memória, evento `schedule-ran` e notificação do Windows (só execuções
/// automáticas; ver `notifications::schedule_ran`).
pub fn report_run(app: &AppHandle, run: ScheduleRun) {
  match &run.error {
    None => log::info!(
      "agendamento \"{}\" ({}) em {}: ok{}",
      run.rule_name,
      run.action.describe(),
      run.device_name,
      if run.manual { " [teste]" } else { "" }
    ),
    Some(e) => log::warn!(
      "agendamento \"{}\" ({}) em {}: erro: {e}{}",
      run.rule_name,
      run.action.describe(),
      run.device_name,
      if run.manual { " [teste]" } else { "" }
    ),
  }
  if let Some(state) = app.try_state::<ScheduleState>()
    && let Ok(mut h) = state.history.lock()
  {
    h.push_front(run.clone());
    h.truncate(HISTORY_LEN);
  }
  crate::notifications::schedule_ran(app, &run); // [notifications]
  if let Err(e) = app.emit(RAN_EVENT, &run) {
    log::warn!("falha ao emitir {RAN_EVENT}: {e}");
  }
}

/// Executa a regra em cada dispositivo alvo (em paralelo) e relata cada resultado.
pub async fn run_rule(app: &AppHandle, rule: &ScheduleRule, manual: bool) -> Vec<ScheduleRun> {
  let lang = app.state::<SettingsState>().lang();
  let name = rule_label(rule);
  let at = crate::sleep_timer::now_ms();
  let devices = app.state::<KnownDevices>().list(app);
  let record = |serial: &str, device_name: &str, result: Result<(), Msg>| ScheduleRun {
    rule_id: rule.id.clone(),
    rule_name: name.clone(),
    serial: serial.to_string(),
    device_name: device_name.to_string(),
    action: rule.action.clone(),
    ok: result.is_ok(),
    error: result.err().map(|e| e.tr(lang)),
    at,
    manual,
  };

  let targets: Vec<KnownDevice> = match &devices {
    Ok(list) => targets(rule, list)
      .into_iter()
      .map(|d| crate::devices::aliased(app, d.clone()))
      .collect(), // [devices]
    Err(_) => Vec::new(),
  };
  let runs: Vec<ScheduleRun> = if targets.is_empty() {
    let err = match devices {
      Err(e) => e,
      Ok(_) if rule.serial == ALL_DEVICES => Msg::ScheduleNoDevices,
      Ok(_) => Msg::UnknownDevice(rule.serial.clone()),
    };
    vec![record(&rule.serial, &rule.serial, Err(err))]
  } else {
    let results =
      futures::future::join_all(targets.iter().map(|d| execute_action(app, d, &rule.action))).await;
    targets
      .iter()
      .zip(results)
      .map(|(d, r)| record(&d.serial, &d.name, r))
      .collect()
  };
  for run in &runs {
    report_run(app, run.clone());
  }
  runs
}

// ---------------------------------------------------------------------------
// Estado e tarefa
// ---------------------------------------------------------------------------

/// Gerenciado pelo Tauri (registrado em [`init`]).
#[derive(Default)]
pub struct ScheduleState {
  tracker: Mutex<Tracker>,
  history: Mutex<VecDeque<ScheduleRun>>,
  task: Mutex<Option<JoinHandle<()>>>,
}

/// Uma verificação: dispara (em tarefas próprias) as regras do minuto.
fn tick(app: &AppHandle) {
  let cfg = app.state::<SettingsState>().get().schedules;
  if !cfg.enabled {
    return;
  }
  let due = app
    .state::<ScheduleState>()
    .tracker
    .lock()
    .map(|mut t| t.due(&cfg.rules, Local::now().naive_local()))
    .unwrap_or_default();
  for rule in due {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
      run_rule(&app, &rule, false).await;
    });
  }
}

/// Tempo até a próxima virada de minuto (+250 ms), no máximo 30 s.
fn until_next_minute() -> Duration {
  let now = Local::now();
  let into = u64::from(now.second()) * 1000 + u64::from(now.timestamp_subsec_millis().min(999));
  Duration::from_millis((60_000u64.saturating_sub(into) + 250).min(30_000))
}

fn start(app: &AppHandle) {
  let state = app.state::<ScheduleState>();
  let Ok(mut task) = state.task.lock() else {
    return;
  };
  if task.is_some() {
    return;
  }
  if let Ok(mut t) = state.tracker.lock() {
    t.restart();
  }
  log::info!("agendamentos: ativados");
  let handle = app.clone();
  *task = Some(tauri::async_runtime::spawn(async move {
    loop {
      tick(&handle);
      tokio::time::sleep(until_next_minute()).await;
    }
  }));
}

fn stop(app: &AppHandle) {
  let state = app.state::<ScheduleState>();
  if let Some(task) = state.task.lock().ok().and_then(|mut t| t.take()) {
    task.abort();
    log::info!("agendamentos: desativados");
  }
}

/// Registra o estado e inicia a tarefa se ativado (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(ScheduleState::default());
  if app.state::<SettingsState>().get().schedules.enabled {
    start(app);
  }
}

pub fn on_settings_changed(app: &AppHandle, old: &ScheduleSettings, new: &ScheduleSettings) {
  if old.enabled != new.enabled {
    if new.enabled {
      start(app);
    } else {
      stop(app);
    }
  }
}

/// Executa um agendamento agora (botão "Testar agora"), mesmo desativado.
#[tauri::command]
pub async fn run_schedule_now(
  app: AppHandle,
  settings: State<'_, SettingsState>,
  rule_id: String,
) -> Result<Vec<ScheduleRun>, String> {
  let rule = settings
    .get()
    .schedules
    .rules
    .into_iter()
    .find(|r| r.id == rule_id)
    .ok_or_else(|| Msg::ScheduleUnknownRule.tr(settings.lang()))?;
  Ok(run_rule(&app, &rule, true).await)
}

/// Últimas execuções (mais recente primeiro; só desta sessão do app).
#[tauri::command]
pub fn get_schedule_history(state: State<'_, ScheduleState>) -> Vec<ScheduleRun> {
  state
    .history
    .lock()
    .map(|h| h.iter().cloned().collect())
    .unwrap_or_default()
}

/// Próximas execuções previstas (vazio com a funcionalidade desativada).
#[tauri::command]
pub fn get_next_schedule_runs(settings: State<'_, SettingsState>) -> Vec<NextRun> {
  let cfg = settings.get().schedules;
  if !cfg.enabled {
    return Vec::new();
  }
  next_runs(&cfg.rules, Local::now().naive_local(), NEXT_RUNS_LIMIT)
    .into_iter()
    .filter_map(|(r, at)| {
      Some(NextRun {
        rule_id: r.id.clone(),
        rule_name: rule_label(r),
        at: Local
          .from_local_datetime(&at)
          .earliest()?
          .timestamp_millis(),
      })
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  fn at(d: u32, h: u32, m: u32, s: u32) -> NaiveDateTime {
    // Dezembro de 2026: dia 13 = domingo, 14 = segunda ... 19 = sábado.
    NaiveDate::from_ymd_opt(2026, 12, d)
      .unwrap()
      .and_hms_opt(h, m, s)
      .unwrap()
  }

  fn rule(id: &str, time: &str, days: &[u8]) -> ScheduleRule {
    ScheduleRule {
      id: id.into(),
      name: format!("Regra {id}"),
      time: time.into(),
      days: days.to_vec(),
      ..Default::default()
    }
  }

  fn device(serial: &str, is_tv: bool) -> KnownDevice {
    KnownDevice {
      serial: serial.into(),
      name: serial.into(),
      model: "M".into(),
      is_tv,
      last_ip: "192.168.0.2".into(),
      macs: vec![],
      last_seen: 0,
    }
  }

  const WEEKDAYS: &[u8] = &[1, 2, 3, 4, 5];
  const EVERY_DAY: &[u8] = &[0, 1, 2, 3, 4, 5, 6];

  #[test]
  fn time_parsing() {
    assert_eq!(parse_time("07:05"), Some((7, 5)));
    assert_eq!(parse_time("00:00"), Some((0, 0)));
    assert_eq!(parse_time("23:59"), Some((23, 59)));
    for bad in [
      "24:00", "12:60", "7:05", "07:5", "07-05", "", "07:05 ", "ab:cd", "０7:05",
    ] {
      assert_eq!(parse_time(bad), None, "{bad}");
    }
  }

  #[test]
  fn weekday_and_due_matching() {
    assert_eq!(weekday_index(at(13, 0, 0, 0).date()), 0);
    assert_eq!(weekday_index(at(14, 0, 0, 0).date()), 1);
    assert_eq!(weekday_index(at(19, 0, 0, 0).date()), 6);

    let r = rule("a", "07:30", WEEKDAYS);
    assert!(rule_due(&r, at(14, 7, 30, 0)));
    assert!(!rule_due(&r, at(14, 7, 31, 0)));
    assert!(!rule_due(&r, at(14, 8, 30, 0)));
    assert!(!rule_due(&r, at(13, 7, 30, 0)), "domingo não é dia útil");
    let off = ScheduleRule {
      enabled: false,
      ..r.clone()
    };
    assert!(!rule_due(&off, at(14, 7, 30, 0)));
  }

  #[test]
  fn runs_once_per_minute() {
    let rules = vec![rule("a", "07:30", EVERY_DAY), rule("b", "07:31", EVERY_DAY)];
    let mut t = Tracker::default();
    assert!(t.due(&rules, at(14, 7, 29, 50)).is_empty());
    let due = t.due(&rules, at(14, 7, 30, 0));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].id, "a");
    // Mesma volta do minuto (acordou duas vezes): nada de novo.
    assert!(t.due(&rules, at(14, 7, 30, 30)).is_empty());
    assert_eq!(t.due(&rules, at(14, 7, 31, 0))[0].id, "b");
    // Reiniciar a tarefa no mesmo minuto não repete.
    t.restart();
    assert!(t.due(&rules, at(14, 7, 31, 20)).is_empty());
    // No dia seguinte roda de novo.
    assert_eq!(t.due(&rules, at(15, 7, 30, 1)).len(), 1);
  }

  #[test]
  fn clock_going_back_does_not_run_twice() {
    let rules = vec![rule("a", "02:30", EVERY_DAY)];
    let mut t = Tracker::default();
    assert!(t.due(&rules, at(14, 2, 29, 0)).is_empty());
    assert_eq!(t.due(&rules, at(14, 2, 30, 0)).len(), 1);
    assert!(t.due(&rules, at(14, 2, 45, 0)).is_empty());
    // Relógio volta uma hora (ajuste / fim do horário de verão).
    assert!(t.due(&rules, at(14, 1, 45, 0)).is_empty());
    assert!(t.due(&rules, at(14, 2, 29, 0)).is_empty());
    assert!(t.due(&rules, at(14, 2, 30, 0)).is_empty());
  }

  #[test]
  fn never_runs_retroactively() {
    let rules = vec![rule("a", "07:00", EVERY_DAY), rule("b", "07:28", EVERY_DAY)];
    // App aberto depois do horário: nada.
    let mut t = Tracker::default();
    assert!(t.due(&rules, at(14, 7, 5, 0)).is_empty());
    // PC dormiu das 06:00 às 07:30: 07:00 perdido; 07:28 está na tolerância.
    let mut t = Tracker::default();
    assert!(t.due(&rules, at(14, 6, 0, 0)).is_empty());
    let due = t.due(&rules, at(14, 7, 30, 5));
    assert_eq!(due.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["b"]);
    // Pausa curta (tarefa atrasou um minuto): o minuto pulado ainda roda.
    let mut t = Tracker::default();
    assert!(t.due(&rules, at(15, 6, 59, 0)).is_empty());
    assert_eq!(t.due(&rules, at(15, 7, 1, 0)).len(), 1);
  }

  #[test]
  fn minutes_window() {
    let now = at(14, 10, 0, 0);
    assert_eq!(minutes_to_check(None, now), vec![now]);
    assert!(minutes_to_check(Some(now), now).is_empty());
    assert_eq!(minutes_to_check(Some(at(14, 11, 0, 0)), now), vec![now]);
    assert_eq!(
      minutes_to_check(Some(at(14, 9, 58, 0)), now),
      vec![at(14, 9, 59, 0), now]
    );
    assert_eq!(
      minutes_to_check(Some(at(14, 8, 0, 0)), now),
      vec![at(14, 9, 58, 0), at(14, 9, 59, 0), now]
    );
  }

  #[test]
  fn next_runs_in_order() {
    let mut weekend = rule("w", "09:00", &[0, 6]);
    weekend.name = "Fim de semana".into();
    let rules = vec![
      rule("a", "07:30", WEEKDAYS),
      weekend,
      ScheduleRule {
        enabled: false,
        ..rule("off", "07:00", EVERY_DAY)
      },
    ];
    // Segunda, 08:00: próximas são terça..sexta 07:30 e sábado 09:00.
    let next = next_runs(&rules, at(14, 8, 0, 0), 5);
    let got: Vec<(&str, NaiveDateTime)> = next.iter().map(|(r, t)| (r.id.as_str(), *t)).collect();
    assert_eq!(
      got,
      vec![
        ("a", at(15, 7, 30, 0)),
        ("a", at(16, 7, 30, 0)),
        ("a", at(17, 7, 30, 0)),
        ("a", at(18, 7, 30, 0)),
        ("w", at(19, 9, 0, 0)),
      ]
    );
    // Antes do horário de hoje: inclui hoje.
    assert_eq!(next_runs(&rules, at(14, 7, 0, 0), 1)[0].1, at(14, 7, 30, 0));
    // Exatamente no horário: já passou.
    assert_eq!(
      next_runs(&rules, at(14, 7, 30, 0), 1)[0].1,
      at(15, 7, 30, 0)
    );
    assert!(next_runs(&[], at(14, 7, 0, 0), 5).is_empty());
  }

  #[test]
  fn targets_resolution() {
    let devices = vec![
      device("TV1", true),
      device("BOX", false),
      device("TV2", true),
    ];
    let r = rule("a", "07:00", EVERY_DAY);
    assert_eq!(targets(&r, &devices).len(), 3);
    let tune = ScheduleRule {
      action: ScheduleAction::TuneChannel {
        channel: "5.1".into(),
      },
      ..r.clone()
    };
    let got: Vec<&str> = targets(&tune, &devices)
      .iter()
      .map(|d| d.serial.as_str())
      .collect();
    assert_eq!(got, ["TV1", "TV2"]);
    let one = ScheduleRule {
      serial: "BOX".into(),
      ..r.clone()
    };
    assert_eq!(targets(&one, &devices)[0].serial, "BOX");
    let missing = ScheduleRule {
      serial: "NOPE".into(),
      ..r
    };
    assert!(targets(&missing, &devices).is_empty());
  }

  #[test]
  fn json_contract() {
    let s: ScheduleSettings = serde_json::from_value(json!({
      "enabled": true,
      "rules": [{
        "id": "r1", "name": "Netflix", "enabled": true, "serial": "*",
        "time": "20:00", "days": [5, 6],
        "action": { "kind": "launchApp", "appId": "12", "appName": "Netflix" }
      }, {
        "id": "r2", "time": "07:00", "action": { "kind": "tuneChannel", "channel": "5.1" }
      }]
    }))
    .unwrap();
    assert!(s.validate().is_ok());
    assert_eq!(
      s.rules[0].action,
      ScheduleAction::LaunchApp {
        app_id: "12".into(),
        app_name: "Netflix".into()
      }
    );
    assert_eq!(s.rules[1].days, EVERY_DAY, "dias padrão: todos");
    let v = serde_json::to_value(&s.rules[0]).unwrap();
    assert_eq!(
      v["action"],
      json!({ "kind": "launchApp", "appId": "12", "appName": "Netflix" })
    );
    assert_eq!(
      serde_json::to_value(ScheduleAction::PowerOn).unwrap(),
      json!({ "kind": "powerOn" })
    );
    assert!(!ScheduleSettings::default().enabled);
  }

  #[test]
  fn validation() {
    let ok = |rules: Vec<ScheduleRule>| {
      ScheduleSettings {
        enabled: true,
        rules,
      }
      .validate()
    };
    assert!(ok(vec![rule("a", "07:00", WEEKDAYS)]).is_ok());
    assert!(matches!(
      ok(
        (0..=MAX_RULES)
          .map(|i| rule(&i.to_string(), "07:00", WEEKDAYS))
          .collect()
      ),
      Err(Msg::ScheduleTooManyRules(_))
    ));
    assert!(matches!(
      ok(vec![
        rule("a", "07:00", WEEKDAYS),
        rule("a", "08:00", WEEKDAYS)
      ]),
      Err(Msg::ScheduleInvalidRule(_))
    ));
    assert!(matches!(
      ok(vec![rule("", "07:00", WEEKDAYS)]),
      Err(Msg::ScheduleInvalidRule(_))
    ));
    assert!(matches!(
      ok(vec![rule("a", "7:00", WEEKDAYS)]),
      Err(Msg::ScheduleInvalidTime(_))
    ));
    assert!(matches!(
      ok(vec![rule("a", "07:00", &[])]),
      Err(Msg::ScheduleNoDays(_))
    ));
    assert!(matches!(
      ok(vec![rule("a", "07:00", &[7])]),
      Err(Msg::ScheduleInvalidRule(_))
    ));
    let with = |action: ScheduleAction| ScheduleRule {
      action,
      ..rule("a", "07:00", WEEKDAYS)
    };
    assert!(matches!(
      ok(vec![with(ScheduleAction::LaunchApp {
        app_id: "../x".into(),
        app_name: String::new()
      })]),
      Err(Msg::InvalidAppId(_))
    ));
    assert!(matches!(
      ok(vec![with(ScheduleAction::TuneChannel {
        channel: "5..1".into()
      })]),
      Err(Msg::InvalidChannel(_))
    ));
    let bad_serial = ScheduleRule {
      serial: "a/b".into(),
      ..rule("a", "07:00", WEEKDAYS)
    };
    assert!(ok(vec![bad_serial]).is_err());
    let long_name = ScheduleRule {
      name: "x".repeat(MAX_NAME_CHARS + 1),
      ..rule("a", "07:00", WEEKDAYS)
    };
    assert!(ok(vec![long_name]).is_err());
  }

  fn run_macro_action(id: &str, name: &str) -> ScheduleAction {
    ScheduleAction::RunMacro {
      macro_id: id.into(),
      macro_name: name.into(),
    }
  }

  #[test]
  fn run_macro_json_and_validation() {
    let a = run_macro_action("m1", "Netflix");
    assert_eq!(
      serde_json::to_value(&a).unwrap(),
      json!({ "kind": "runMacro", "macroId": "m1", "macroName": "Netflix" })
    );
    let back: ScheduleAction =
      serde_json::from_value(json!({ "kind": "runMacro", "macroId": "m1" })).unwrap();
    assert_eq!(back, run_macro_action("m1", ""));
    assert_eq!(a.describe(), "macro Netflix (m1)");
    assert!(!a.needs_tv());

    let with = |action: ScheduleAction| ScheduleSettings {
      enabled: true,
      rules: vec![ScheduleRule {
        action,
        ..rule("a", "07:00", WEEKDAYS)
      }],
    };
    // A macro não precisa existir para salvar (pode ter sido excluída).
    assert!(with(run_macro_action("nao-existe", "X")).validate().is_ok());
    assert!(matches!(
      with(run_macro_action("../x", "X")).validate(),
      Err(Msg::ScheduleInvalidRule(_))
    ));
    assert!(with(run_macro_action("", "X")).validate().is_err());
    assert!(
      with(run_macro_action("m1", &"x".repeat(61)))
        .validate()
        .is_err()
    );
    // "Todos os dispositivos": vale para TVs e caixas.
    let devices = vec![device("TV1", true), device("BOX", false)];
    let all = ScheduleRule {
      action: run_macro_action("m1", "X"),
      ..rule("a", "07:00", WEEKDAYS)
    };
    assert_eq!(targets(&all, &devices).len(), 2);
  }

  /// Executor de macros falso: registra as chamadas e devolve `result`.
  struct FakeMacros {
    calls: Mutex<Vec<(String, String)>>,
    result: Result<(), Msg>,
  }

  impl FakeMacros {
    fn new(result: Result<(), Msg>) -> Self {
      Self {
        calls: Mutex::new(Vec::new()),
        result,
      }
    }
    fn calls(&self) -> Vec<(String, String)> {
      self.calls.lock().unwrap().clone()
    }
  }

  impl MacroRunner for FakeMacros {
    fn run_macro(
      &self,
      macro_id: &str,
      serial: &str,
    ) -> impl Future<Output = Result<(), Msg>> + Send {
      self
        .calls
        .lock()
        .unwrap()
        .push((macro_id.to_string(), serial.to_string()));
      let result = self.result.clone();
      async move { result }
    }
  }

  #[tokio::test]
  async fn run_macro_routes_to_the_macro_runner() {
    let fake = FakeMacros::new(Ok(()));
    let box_ = device("BOX", false);
    let r = execute_with(&fake, &box_, &run_macro_action("m1", "Netflix")).await;
    assert_eq!(r, Ok(()));
    assert_eq!(fake.calls(), vec![("m1".to_string(), "BOX".to_string())]);

    // Erros da macro passam adiante.
    let fake = FakeMacros::new(Err(Msg::MacroCancelled));
    let r = execute_with(&fake, &box_, &run_macro_action("m1", "Netflix")).await;
    assert_eq!(r, Err(Msg::MacroCancelled));
    let fake = FakeMacros::new(Err(Msg::MacrosDisabled));
    let r = execute_with(&fake, &box_, &run_macro_action("m1", "Netflix")).await;
    assert_eq!(r, Err(Msg::MacrosDisabled));

    // Macro excluída: mensagem clara com o nome salvo (ou o id).
    let fake = FakeMacros::new(Err(Msg::MacroNotFound("m1".into())));
    let r = execute_with(&fake, &box_, &run_macro_action("m1", "Netflix")).await;
    assert_eq!(r, Err(Msg::ScheduleMacroMissing("Netflix".into())));
    let r = execute_with(&fake, &box_, &run_macro_action("m1", " ")).await;
    assert_eq!(r, Err(Msg::ScheduleMacroMissing("m1".into())));
    assert!(
      Msg::ScheduleMacroMissing("Netflix".into())
        .tr(Lang::PtBr)
        .contains("não existe mais")
    );
  }

  #[tokio::test]
  async fn other_actions_do_not_touch_the_macro_runner() {
    // Ações que falham na validação (sem rede): o executor de macros não é chamado.
    let fake = FakeMacros::new(Ok(()));
    let mut bad_ip = device("TV1", true);
    bad_ip.last_ip = "x".into();
    assert!(
      execute_with(&fake, &bad_ip, &ScheduleAction::PowerOff)
        .await
        .is_err()
    );
    let tune = ScheduleAction::TuneChannel {
      channel: "5.1".into(),
    };
    assert_eq!(
      execute_with(&fake, &device("BOX", false), &tune).await,
      Err(Msg::ScheduleNotTv("BOX".into()))
    );
    assert!(fake.calls().is_empty());
  }
}
