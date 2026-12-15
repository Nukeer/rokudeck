//! Macros de teclas: sequências de passos (teclas, texto, abrir app, sintonizar
//! canal, esperar, buscar) salvas nas configurações e executadas em ordem
//! contra uma TV.
//!
//! - As macros ficam em `settings.json` (`macros.items`); a funcionalidade vem
//!   desligada (`macros.enabled = false`).
//! - [`run_macro`] é a API para outros módulos (agendamentos, atalhos globais):
//!   executa até o fim e devolve o resultado. Os comandos `run_macro` /
//!   `cancel_macro` (em [`commands`]) servem ao frontend e retornam na hora.
//! - O IP é resolvido pelo serial nos dispositivos conhecidos (`last_ip`).
//! - **Uma execução por dispositivo**: iniciar outra macro numa TV que já está
//!   executando uma é **recusado** ([`Msg::MacroAlreadyRunning`]); cancele a
//!   atual antes. Assim um clique duplo ou um agendamento não reinicia (nem
//!   embaralha) uma macro em andamento.
//! - Entre dois passos de ação espera-se `delay_ms`; um passo `wait`
//!   substitui esse intervalo (não soma). Um passo que falha encerra a macro.
//! - Eventos: `macro-progress` (`{ macroId, serial, step, total }`, antes de
//!   cada passo, `step` começa em 1) e `macro-finished`
//!   (`{ macroId, macroName, serial, deviceName, ok, cancelled, error?, origin }`;
//!   `origin` = `"ui"` | `"schedule"` | `"shortcut"` | `"api"`, ver [`MacroOrigin`]).
//! - Notificação do Windows ao terminar: só nas execuções por atalho global
//!   (ver `notifications::macro_finished`).
//! - A execução recebe um [`StepExecutor`], para os testes não usarem a rede.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{oneshot, watch};

use crate::ecp;
use crate::i18n::Msg;
use crate::known::KnownDevices;
use crate::settings::SettingsState;

pub const PROGRESS_EVENT: &str = "macro-progress";
pub const FINISHED_EVENT: &str = "macro-finished";

pub const MAX_MACROS: usize = 30;
pub const MAX_STEPS: usize = 50;
pub const MAX_NAME_CHARS: usize = 60;
const MAX_ID_LEN: usize = 64;
pub const DEFAULT_DELAY_MS: u32 = 600;
pub const MAX_DELAY_MS: u32 = 10_000;
pub const MIN_WAIT_MS: u32 = 100;
pub const MAX_WAIT_MS: u32 = 30_000;
/// Mesmo limite do comando `send_text`.
pub const MAX_TEXT_CHARS: usize = 500;
const MAX_APP_NAME_CHARS: usize = 100;

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

/// Um passo. JSON: `{ "kind": "key", "key": "Home" }`,
/// `{ "kind": "launchApp", "appId": "12", "appName": "Netflix" }`...
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
  tag = "kind",
  rename_all = "camelCase",
  rename_all_fields = "camelCase"
)]
pub enum MacroStep {
  /// Tecla do controle (mesma lista de `ecp::VALID_KEYS`).
  Key { key: String },
  /// Texto digitado (teclado na tela da TV).
  Text { text: String },
  /// Abre um app; `app_name` é só para exibição.
  LaunchApp {
    app_id: String,
    #[serde(default)]
    app_name: String,
  },
  /// Sintoniza um canal da TV aberta ("5.1").
  TuneChannel { channel: String },
  /// Espera `ms` milissegundos (100 a 30000), no lugar do intervalo padrão.
  Wait { ms: u32 },
  /// Busca da Roku (`/search/browse`), opcionalmente num app.
  SearchKeyword {
    keyword: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider_id: Option<String>,
    #[serde(default)]
    launch: bool,
  },
}

impl MacroStep {
  pub fn validate(&self) -> Result<(), Msg> {
    match self {
      MacroStep::Key { key } => ecp::validate_key(key).map(|_| ()),
      MacroStep::Text { text } => match text.chars().count() {
        0 => Err(Msg::MacroEmptyText),
        n if n > MAX_TEXT_CHARS => Err(Msg::TextTooLong),
        _ => Ok(()),
      },
      MacroStep::LaunchApp { app_id, app_name } => {
        ecp::validate_app_id(app_id)?;
        if app_name.chars().count() > MAX_APP_NAME_CHARS {
          return Err(Msg::MacroAppNameTooLong);
        }
        Ok(())
      }
      MacroStep::TuneChannel { channel } => ecp::validate_channel(channel),
      MacroStep::Wait { ms } => {
        if (MIN_WAIT_MS..=MAX_WAIT_MS).contains(ms) {
          Ok(())
        } else {
          Err(Msg::MacroInvalidWait)
        }
      }
      MacroStep::SearchKeyword {
        keyword,
        provider_id,
        ..
      } => {
        ecp::validate_keyword(keyword)?;
        if let Some(p) = provider_id {
          ecp::validate_app_id(p)?;
        }
        Ok(())
      }
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Macro {
  /// Identificador estável (letras, dígitos, `-` e `_`; até 64).
  pub id: String,
  pub name: String,
  pub steps: Vec<MacroStep>,
  /// Intervalo padrão entre passos, em ms (0 a 10000).
  pub delay_ms: u32,
}

impl Default for Macro {
  fn default() -> Self {
    Self {
      id: String::new(),
      name: String::new(),
      steps: Vec::new(),
      delay_ms: DEFAULT_DELAY_MS,
    }
  }
}

/// Identificador de macro válido (também usado por agendamentos e atalhos).
pub fn valid_id(id: &str) -> bool {
  !id.is_empty()
    && id.len() <= MAX_ID_LEN
    && id
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Macro {
  pub fn validate(&self) -> Result<(), Msg> {
    if !valid_id(&self.id) {
      return Err(Msg::MacroInvalidId(self.id.clone()));
    }
    let name = self.name.trim();
    let n = name.chars().count();
    if n == 0 || n > MAX_NAME_CHARS || name.chars().any(char::is_control) {
      return Err(Msg::MacroInvalidName);
    }
    if self.delay_ms > MAX_DELAY_MS {
      return Err(Msg::MacroInvalidDelay(name.to_string()));
    }
    if self.steps.is_empty() {
      return Err(Msg::MacroNoSteps(name.to_string()));
    }
    if self.steps.len() > MAX_STEPS {
      return Err(Msg::MacroTooManySteps(name.to_string(), MAX_STEPS));
    }
    for (i, step) in self.steps.iter().enumerate() {
      step
        .validate()
        .map_err(|e| Msg::MacroInvalidStep(name.to_string(), i + 1, Box::new(e)))?;
    }
    Ok(())
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MacrosSettings {
  /// Desligado: a interface de macros some e nada é executado.
  pub enabled: bool,
  pub items: Vec<Macro>,
}

impl MacrosSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.items.len() > MAX_MACROS {
      return Err(Msg::MacrosTooMany(MAX_MACROS));
    }
    let mut ids = HashSet::new();
    for m in &self.items {
      m.validate()?;
      if !ids.insert(m.id.as_str()) {
        return Err(Msg::MacroDuplicateId(m.id.clone()));
      }
    }
    Ok(())
  }

  pub fn find(&self, id: &str) -> Option<&Macro> {
    self.items.iter().find(|m| m.id == id)
  }
}

// ---------------------------------------------------------------------------
// Execução (pura, testável com um executor falso)
// ---------------------------------------------------------------------------

/// Executa um passo de ação na TV. Passos `wait` não chegam aqui (a espera é
/// feita por [`execute_steps`], cancelável).
pub trait StepExecutor {
  fn execute(&self, step: &MacroStep) -> impl Future<Output = Result<(), Msg>> + Send;
}

/// Resultado de [`execute_steps`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
  Completed,
  Cancelled,
  /// `step` começa em 1.
  Failed {
    step: usize,
    error: Msg,
  },
}

/// Pausa antes do passo `i`: o intervalo padrão entre dois passos de ação;
/// zero no primeiro passo e junto de um `wait` (que já é a pausa).
pub fn gap_before(steps: &[MacroStep], i: usize, delay_ms: u32) -> u32 {
  if i == 0
    || i >= steps.len()
    || matches!(steps[i], MacroStep::Wait { .. })
    || matches!(steps[i - 1], MacroStep::Wait { .. })
  {
    0
  } else {
    delay_ms
  }
}

/// Termina quando `cancel` vira `true` (nunca, se o remetente sumir).
async fn cancelled(cancel: &mut watch::Receiver<bool>) {
  loop {
    if *cancel.borrow_and_update() {
      return;
    }
    if cancel.changed().await.is_err() {
      std::future::pending::<()>().await;
    }
  }
}

/// `None` se cancelado antes de `fut` terminar.
async fn or_cancel<F: Future>(cancel: &mut watch::Receiver<bool>, fut: F) -> Option<F::Output> {
  tokio::select! {
    biased;
    _ = cancelled(cancel) => None,
    out = fut => Some(out),
  }
}

fn sleep_ms(ms: u32) -> tokio::time::Sleep {
  tokio::time::sleep(Duration::from_millis(u64::from(ms)))
}

/// Executa os passos em ordem. `on_step(n, total)` é chamado antes de cada
/// passo (`n` começa em 1). Para no primeiro erro ou quando `cancel` vira `true`.
pub async fn execute_steps<E: StepExecutor>(
  steps: &[MacroStep],
  delay_ms: u32,
  exec: &E,
  mut cancel: watch::Receiver<bool>,
  mut on_step: impl FnMut(usize, usize),
) -> RunOutcome {
  let total = steps.len();
  for (i, step) in steps.iter().enumerate() {
    let gap = gap_before(steps, i, delay_ms);
    if gap > 0 && or_cancel(&mut cancel, sleep_ms(gap)).await.is_none() {
      return RunOutcome::Cancelled;
    }
    if *cancel.borrow() {
      return RunOutcome::Cancelled;
    }
    on_step(i + 1, total);
    let result = match step {
      MacroStep::Wait { ms } => or_cancel(&mut cancel, sleep_ms(*ms)).await.map(Ok),
      action => or_cancel(&mut cancel, exec.execute(action)).await,
    };
    match result {
      None => return RunOutcome::Cancelled,
      Some(Err(error)) => return RunOutcome::Failed { step: i + 1, error },
      Some(Ok(())) => {}
    }
  }
  RunOutcome::Completed
}

/// Executor real: comandos ECP para `ip`.
pub struct EcpExecutor {
  pub ip: Ipv4Addr,
}

impl StepExecutor for EcpExecutor {
  fn execute(&self, step: &MacroStep) -> impl Future<Output = Result<(), Msg>> + Send {
    let ip = self.ip;
    let step = step.clone();
    async move {
      match &step {
        MacroStep::Key { key } => {
          let key = ecp::validate_key(key)?;
          Ok(ecp::keypress(ip, key).await?)
        }
        MacroStep::Text { text } => Ok(ecp::send_text(ip, text).await?),
        MacroStep::LaunchApp { app_id, .. } => Ok(ecp::launch(ip, app_id).await?),
        MacroStep::TuneChannel { channel } => Ok(ecp::launch_tv_channel(ip, channel).await?),
        MacroStep::Wait { ms } => {
          sleep_ms(*ms).await;
          Ok(())
        }
        MacroStep::SearchKeyword {
          keyword,
          provider_id,
          launch,
        } => {
          let keyword = ecp::validate_keyword(keyword)?;
          let launch = *launch && provider_id.is_some();
          Ok(ecp::search_browse(ip, keyword, provider_id.as_deref(), launch).await?)
        }
      }
    }
  }
}

// ---------------------------------------------------------------------------
// Estado: execuções em andamento (uma por dispositivo)
// ---------------------------------------------------------------------------

struct RunEntry {
  id: u64,
  macro_id: String,
  cancel: watch::Sender<bool>,
}

/// Uma execução em andamento (comando `get_running_macros`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningMacro {
  pub serial: String,
  pub macro_id: String,
}

/// Execuções em andamento, por serial (gerenciado pelo Tauri, ver [`init`]).
#[derive(Default)]
pub struct MacroRuns {
  entries: Mutex<HashMap<String, RunEntry>>,
  next_id: AtomicU64,
}

impl MacroRuns {
  /// Registra uma execução em `serial`; recusa se já houver uma.
  fn begin(
    &self,
    serial: &str,
    macro_id: &str,
    device_name: &str,
  ) -> Result<(u64, watch::Receiver<bool>), Msg> {
    let mut map = self.entries.lock().map_err(|_| Msg::MacrosUnavailable)?;
    if map.contains_key(serial) {
      return Err(Msg::MacroAlreadyRunning(device_name.to_string()));
    }
    let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    let (tx, rx) = watch::channel(false);
    map.insert(
      serial.to_string(),
      RunEntry {
        id,
        macro_id: macro_id.to_string(),
        cancel: tx,
      },
    );
    Ok((id, rx))
  }

  /// Remove a execução se ainda for a mesma.
  fn finish(&self, serial: &str, id: u64) {
    if let Ok(mut map) = self.entries.lock()
      && map.get(serial).is_some_and(|e| e.id == id)
    {
      map.remove(serial);
    }
  }

  /// Pede o cancelamento da execução em `serial`; `true` se havia uma.
  pub fn cancel(&self, serial: &str) -> bool {
    self
      .entries
      .lock()
      .ok()
      .and_then(|map| map.get(serial).map(|e| e.cancel.send_replace(true)))
      .is_some()
  }

  /// Cancela todas; devolve quantas havia.
  pub fn cancel_all(&self) -> usize {
    self
      .entries
      .lock()
      .map(|map| {
        for e in map.values() {
          e.cancel.send_replace(true);
        }
        map.len()
      })
      .unwrap_or(0)
  }

  /// Execuções em andamento, ordenadas por serial.
  pub fn list(&self) -> Vec<RunningMacro> {
    let mut out: Vec<RunningMacro> = self
      .entries
      .lock()
      .map(|map| {
        map
          .iter()
          .map(|(serial, e)| RunningMacro {
            serial: serial.clone(),
            macro_id: e.macro_id.clone(),
          })
          .collect()
      })
      .unwrap_or_default();
    out.sort_by(|a, b| a.serial.cmp(&b.serial));
    out
  }
}

// ---------------------------------------------------------------------------
// Integração com o app
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload<'a> {
  macro_id: &'a str,
  serial: &'a str,
  step: usize,
  total: usize,
}

/// Quem iniciou a execução (decide a notificação do Windows ao terminar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MacroOrigin {
  /// Botão "Executar" na janela.
  Ui,
  /// Agendamento com a ação "Executar macro".
  Schedule,
  /// Atalho global ligado à macro.
  Shortcut,
  /// [integrations] API local ou comando MQTT (automação residencial).
  Api,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FinishedPayload {
  macro_id: String,
  macro_name: String,
  serial: String,
  device_name: String,
  ok: bool,
  cancelled: bool,
  /// Texto no idioma do usuário quando falhou.
  #[serde(skip_serializing_if = "Option::is_none")]
  error: Option<String>,
  origin: MacroOrigin,
}

fn emit<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
  if let Err(e) = app.emit(event, payload) {
    log::warn!("falha ao emitir {event}: {e}");
  }
}

/// Valida, registra e inicia a execução em segundo plano. O receptor recebe o
/// resultado quando ela termina.
fn start(
  app: &AppHandle,
  macro_id: &str,
  serial: &str,
  origin: MacroOrigin,
) -> Result<oneshot::Receiver<Result<(), Msg>>, Msg> {
  let cfg = app.state::<SettingsState>().get().macros;
  if !cfg.enabled {
    return Err(Msg::MacrosDisabled);
  }
  let mac = cfg
    .find(macro_id)
    .cloned()
    .ok_or_else(|| Msg::MacroNotFound(macro_id.to_string()))?;
  let device = app
    .state::<KnownDevices>()
    .get(app, serial)?
    .map(|d| crate::devices::aliased(app, d)) // [devices] nome exibido
    .ok_or_else(|| Msg::UnknownDevice(serial.to_string()))?;
  let ip = ecp::validate_ip(&device.last_ip)?;
  let (run_id, cancel) = app
    .state::<MacroRuns>()
    .begin(serial, &mac.id, &device.name)?;
  log::info!(
    "macro \"{}\" iniciada em {serial} ({} passos)",
    mac.name,
    mac.steps.len()
  );

  let (tx, rx) = oneshot::channel();
  let app = app.clone();
  let serial = serial.to_string();
  tauri::async_runtime::spawn(async move {
    let exec = EcpExecutor { ip };
    let outcome = execute_steps(&mac.steps, mac.delay_ms, &exec, cancel, |step, total| {
      let payload = ProgressPayload {
        macro_id: &mac.id,
        serial: &serial,
        step,
        total,
      };
      emit(&app, PROGRESS_EVENT, payload);
    })
    .await;
    app.state::<MacroRuns>().finish(&serial, run_id);

    let result = match outcome {
      RunOutcome::Completed => {
        log::info!("macro \"{}\" concluída em {serial}", mac.name);
        Ok(())
      }
      RunOutcome::Cancelled => {
        log::info!("macro \"{}\" cancelada em {serial}", mac.name);
        Err(Msg::MacroCancelled)
      }
      RunOutcome::Failed { step, error } => {
        log::warn!(
          "macro \"{}\" falhou em {serial} no passo {step}: {error:?}",
          mac.name
        );
        Err(Msg::MacroStepFailed(step, Box::new(error)))
      }
    };
    let lang = app.state::<SettingsState>().lang();
    let payload = FinishedPayload {
      macro_id: mac.id.clone(),
      macro_name: mac.name.clone(),
      serial: serial.clone(),
      device_name: device.name,
      ok: result.is_ok(),
      cancelled: matches!(result, Err(Msg::MacroCancelled)),
      error: result.as_ref().err().map(|e| e.tr(lang)),
      origin,
    };
    // [notifications]
    crate::notifications::macro_finished(
      &app,
      origin,
      &payload.macro_name,
      &payload.device_name,
      payload.cancelled,
      payload.error.as_deref(),
    );
    emit(&app, FINISHED_EVENT, payload);
    let _ = tx.send(result);
  });
  Ok(rx)
}

/// Executa a macro `macro_id` na TV `target_serial` e espera o fim.
///
/// API para outros módulos (agendamentos, atalhos globais; `origin` diz
/// qual). Emite os mesmos eventos que a execução pela interface. Erros:
/// funcionalidade desligada,
/// macro/TV desconhecida, TV já executando uma macro
/// ([`Msg::MacroAlreadyRunning`]), cancelamento ([`Msg::MacroCancelled`]) ou
/// falha de um passo ([`Msg::MacroStepFailed`]).
pub async fn run_macro(
  app: &AppHandle,
  macro_id: &str,
  target_serial: &str,
  origin: MacroOrigin,
) -> Result<(), Msg> {
  let rx = start(app, macro_id, target_serial, origin)?;
  rx.await.unwrap_or(Err(Msg::MacroCancelled))
}

/// Inicia a macro e retorna na hora (sem esperar o fim). Erro só se ela não
/// pôde começar (mesmos casos de [`run_macro`], menos os do andamento).
pub fn spawn_macro(
  app: &AppHandle,
  macro_id: &str,
  target_serial: &str,
  origin: MacroOrigin,
) -> Result<(), Msg> {
  start(app, macro_id, target_serial, origin).map(|_| ())
}

/// Pede o cancelamento da macro em execução na TV; `true` se havia uma.
pub fn cancel_macro(app: &AppHandle, serial: &str) -> bool {
  app.state::<MacroRuns>().cancel(serial)
}

/// Registra o estado (chamado no `setup`).
pub fn init(app: &AppHandle) {
  app.manage(MacroRuns::default());
}

/// Desligar a funcionalidade cancela as execuções em andamento.
pub fn on_settings_changed(app: &AppHandle, old: &MacrosSettings, new: &MacrosSettings) {
  if old.enabled && !new.enabled {
    let n = app.state::<MacroRuns>().cancel_all();
    if n > 0 {
      log::info!("macros desativadas: {n} execução(ões) cancelada(s)");
    }
  }
}

/// Comandos Tauri (num submódulo para não colidir com a API [`run_macro`]).
pub mod commands {
  use tauri::{AppHandle, State};

  use crate::i18n::TrResult;
  use crate::settings::SettingsState;

  /// Inicia a macro e retorna na hora; o andamento chega pelos eventos
  /// `macro-progress` / `macro-finished`.
  #[tauri::command]
  pub async fn run_macro(
    app: AppHandle,
    settings: State<'_, SettingsState>,
    macro_id: String,
    serial: String,
  ) -> Result<(), String> {
    super::spawn_macro(&app, &macro_id, &serial, super::MacroOrigin::Ui).tr_err(settings.lang())
  }

  /// Execuções em andamento (para a interface se situar ao abrir).
  #[tauri::command]
  pub fn get_running_macros(runs: State<'_, super::MacroRuns>) -> Vec<super::RunningMacro> {
    runs.list()
  }

  /// Cancela a macro em execução na TV; `false` se não havia nenhuma.
  #[tauri::command]
  pub fn cancel_macro(app: AppHandle, serial: String) -> bool {
    super::cancel_macro(&app, &serial)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  use std::sync::Arc;
  use std::time::Instant;

  fn key(k: &str) -> MacroStep {
    MacroStep::Key { key: k.into() }
  }

  fn mac(id: &str, steps: Vec<MacroStep>) -> Macro {
    Macro {
      id: id.into(),
      name: format!("Macro {id}"),
      steps,
      delay_ms: DEFAULT_DELAY_MS,
    }
  }

  fn all_step_kinds() -> Vec<MacroStep> {
    vec![
      key("Home"),
      MacroStep::Text {
        text: "olá".into()
      },
      MacroStep::LaunchApp {
        app_id: "12".into(),
        app_name: "Netflix".into(),
      },
      MacroStep::TuneChannel {
        channel: "5.1".into(),
      },
      MacroStep::Wait { ms: 1500 },
      MacroStep::SearchKeyword {
        keyword: "Duna".into(),
        provider_id: None,
        launch: false,
      },
    ]
  }

  #[test]
  fn defaults_are_off_and_backward_compatible() {
    let s = MacrosSettings::default();
    assert!(!s.enabled);
    assert!(s.items.is_empty());
    assert_eq!(
      serde_json::from_str::<MacrosSettings>("{}").unwrap(),
      MacrosSettings::default()
    );
    let m: Macro = serde_json::from_str(r#"{"id":"a","name":"A"}"#).unwrap();
    assert_eq!(m.delay_ms, DEFAULT_DELAY_MS);
    assert!(m.steps.is_empty());
  }

  #[test]
  fn step_json_shape() {
    let v = serde_json::to_value(all_step_kinds()).unwrap();
    assert_eq!(
      v,
      json!([
        { "kind": "key", "key": "Home" },
        { "kind": "text", "text": "olá" },
        { "kind": "launchApp", "appId": "12", "appName": "Netflix" },
        { "kind": "tuneChannel", "channel": "5.1" },
        { "kind": "wait", "ms": 1500 },
        { "kind": "searchKeyword", "keyword": "Duna", "launch": false },
      ])
    );
    let back: Vec<MacroStep> = serde_json::from_value(v).unwrap();
    assert_eq!(back, all_step_kinds());
    // Campos opcionais podem faltar.
    let s: MacroStep =
      serde_json::from_value(json!({ "kind": "launchApp", "appId": "837" })).unwrap();
    assert_eq!(
      s,
      MacroStep::LaunchApp {
        app_id: "837".into(),
        app_name: String::new()
      }
    );
    let s: MacroStep = serde_json::from_value(
      json!({ "kind": "searchKeyword", "keyword": "x", "providerId": "12", "launch": true }),
    )
    .unwrap();
    assert!(matches!(
      s,
      MacroStep::SearchKeyword {
        launch: true,
        provider_id: Some(_),
        ..
      }
    ));
    // Tipo desconhecido é recusado.
    assert!(serde_json::from_value::<MacroStep>(json!({ "kind": "reboot" })).is_err());
    // Macro inteira em camelCase.
    let m = serde_json::to_value(mac("m1", vec![key("Up")])).unwrap();
    assert_eq!(m["delayMs"], json!(DEFAULT_DELAY_MS));
  }

  #[test]
  fn validation_accepts_valid_macros() {
    let s = MacrosSettings {
      enabled: true,
      items: vec![mac("m-1", all_step_kinds()), mac("m_2", vec![key("Up")])],
    };
    assert_eq!(s.validate(), Ok(()));
    assert_eq!(s.find("m_2").map(|m| m.steps.len()), Some(1));
    assert!(s.find("nope").is_none());
  }

  #[test]
  fn validation_limits() {
    let many = MacrosSettings {
      enabled: true,
      items: (0..=MAX_MACROS)
        .map(|i| mac(&format!("m{i}"), vec![key("Up")]))
        .collect(),
    };
    assert_eq!(many.validate(), Err(Msg::MacrosTooMany(MAX_MACROS)));

    let dup = MacrosSettings {
      enabled: true,
      items: vec![mac("a", vec![key("Up")]), mac("a", vec![key("Down")])],
    };
    assert_eq!(dup.validate(), Err(Msg::MacroDuplicateId("a".into())));

    for bad in ["", "a b", "x/y", &"a".repeat(65)] {
      assert_eq!(
        mac(bad, vec![key("Up")]).validate(),
        Err(Msg::MacroInvalidId(bad.to_string()))
      );
    }

    let mut m = mac("a", vec![key("Up")]);
    m.name = "   ".into();
    assert_eq!(m.validate(), Err(Msg::MacroInvalidName));
    m.name = "x".repeat(MAX_NAME_CHARS + 1);
    assert_eq!(m.validate(), Err(Msg::MacroInvalidName));

    let mut m = mac("a", vec![key("Up")]);
    m.delay_ms = MAX_DELAY_MS + 1;
    assert!(matches!(m.validate(), Err(Msg::MacroInvalidDelay(_))));

    assert!(matches!(
      mac("a", vec![]).validate(),
      Err(Msg::MacroNoSteps(_))
    ));
    assert!(matches!(
      mac("a", vec![key("Up"); MAX_STEPS + 1]).validate(),
      Err(Msg::MacroTooManySteps(_, MAX_STEPS))
    ));
    assert_eq!(mac("a", vec![key("Up"); MAX_STEPS]).validate(), Ok(()));
  }

  #[test]
  fn validation_of_each_step_reuses_ecp_rules() {
    let invalid = [
      (key("Reboot"), Msg::UnknownKey("Reboot".into())),
      (
        MacroStep::Text {
          text: String::new(),
        },
        Msg::MacroEmptyText,
      ),
      (
        MacroStep::Text {
          text: "a".repeat(MAX_TEXT_CHARS + 1),
        },
        Msg::TextTooLong,
      ),
      (
        MacroStep::LaunchApp {
          app_id: "../x".into(),
          app_name: String::new(),
        },
        Msg::InvalidAppId("../x".into()),
      ),
      (
        MacroStep::LaunchApp {
          app_id: "12".into(),
          app_name: "n".repeat(MAX_APP_NAME_CHARS + 1),
        },
        Msg::MacroAppNameTooLong,
      ),
      (
        MacroStep::TuneChannel {
          channel: "5..1".into(),
        },
        Msg::InvalidChannel("5..1".into()),
      ),
      (
        MacroStep::Wait {
          ms: MIN_WAIT_MS - 1,
        },
        Msg::MacroInvalidWait,
      ),
      (
        MacroStep::Wait {
          ms: MAX_WAIT_MS + 1,
        },
        Msg::MacroInvalidWait,
      ),
      (
        MacroStep::SearchKeyword {
          keyword: "  ".into(),
          provider_id: None,
          launch: false,
        },
        Msg::InvalidKeyword,
      ),
      (
        MacroStep::SearchKeyword {
          keyword: "x".into(),
          provider_id: Some("a/b".into()),
          launch: true,
        },
        Msg::InvalidAppId("a/b".into()),
      ),
    ];
    for (step, err) in invalid {
      assert_eq!(step.validate(), Err(err.clone()), "{step:?}");
      // Na macro, o erro aponta o passo (contando de 1).
      assert_eq!(
        mac("a", vec![key("Up"), step]).validate(),
        Err(Msg::MacroInvalidStep("Macro a".into(), 2, Box::new(err)))
      );
    }
    assert_eq!(MacroStep::Wait { ms: MIN_WAIT_MS }.validate(), Ok(()));
    assert_eq!(MacroStep::Wait { ms: MAX_WAIT_MS }.validate(), Ok(()));
  }

  #[test]
  fn settings_patch_validates_macros() {
    use crate::settings::{Settings, apply_patch};
    let ok = apply_patch(
      &Settings::default(),
      json!({ "macros": { "enabled": true, "items": [
        { "id": "m1", "name": "Netflix", "delayMs": 800, "steps": [
          { "kind": "key", "key": "Home" },
          { "kind": "wait", "ms": 2000 },
          { "kind": "launchApp", "appId": "12", "appName": "Netflix" }
        ] }
      ] } }),
    )
    .unwrap();
    assert!(ok.macros.enabled);
    assert_eq!(ok.macros.items[0].steps.len(), 3);
    assert_eq!(ok.macros.items[0].delay_ms, 800);
    assert!(
      apply_patch(
        &ok,
        json!({ "macros": { "items": [ { "id": "m1", "name": "X", "steps": [ { "kind": "wait", "ms": 5 } ] } ] } }),
      )
      .is_err()
    );
  }

  #[test]
  fn gaps_between_steps() {
    let steps = vec![
      key("Home"),
      key("Up"),
      MacroStep::Wait { ms: 500 },
      key("Select"),
    ];
    let gaps: Vec<u32> = (0..steps.len())
      .map(|i| gap_before(&steps, i, 600))
      .collect();
    // Antes do primeiro: nada; entre ações: o padrão; junto de um wait: nada (o wait é a pausa).
    assert_eq!(gaps, vec![0, 600, 0, 0]);
  }

  /// Executor falso: registra os passos; pode falhar num passo ou demorar.
  #[derive(Default, Clone)]
  struct Fake {
    log: Arc<Mutex<Vec<(String, Instant)>>>,
    fail_on: Option<String>,
    each_ms: u64,
  }

  impl Fake {
    fn done(&self) -> Vec<String> {
      self
        .log
        .lock()
        .unwrap()
        .iter()
        .map(|(s, _)| s.clone())
        .collect()
    }
  }

  impl StepExecutor for Fake {
    fn execute(&self, step: &MacroStep) -> impl Future<Output = Result<(), Msg>> + Send {
      let label = match step {
        MacroStep::Key { key } => format!("key:{key}"),
        MacroStep::Text { text } => format!("text:{text}"),
        MacroStep::LaunchApp { app_id, .. } => format!("app:{app_id}"),
        MacroStep::TuneChannel { channel } => format!("ch:{channel}"),
        MacroStep::Wait { ms } => format!("wait:{ms}"),
        MacroStep::SearchKeyword { keyword, .. } => format!("search:{keyword}"),
      };
      let this = self.clone();
      async move {
        if this.each_ms > 0 {
          tokio::time::sleep(Duration::from_millis(this.each_ms)).await;
        }
        this
          .log
          .lock()
          .unwrap()
          .push((label.clone(), Instant::now()));
        if this.fail_on.as_deref() == Some(label.as_str()) {
          Err(Msg::TvUnreachable)
        } else {
          Ok(())
        }
      }
    }
  }

  #[tokio::test]
  async fn runs_steps_in_order_with_delays_and_waits() {
    let fake = Fake::default();
    let (_tx, rx) = watch::channel(false);
    let mut progress = Vec::new();
    let mut steps = all_step_kinds();
    steps[4] = MacroStep::Wait { ms: 120 };
    let start = Instant::now();
    let out = execute_steps(&steps, 40, &fake, rx, |n, total| progress.push((n, total))).await;
    assert_eq!(out, RunOutcome::Completed);
    // O wait não chega ao executor; o resto vai em ordem.
    assert_eq!(
      fake.done(),
      vec!["key:Home", "text:olá", "app:12", "ch:5.1", "search:Duna"]
    );
    assert_eq!(progress, (1..=6).map(|n| (n, 6)).collect::<Vec<_>>());
    // 3 intervalos de 40 ms (entre as 4 primeiras ações) + o wait de 120 ms.
    assert!(start.elapsed() >= Duration::from_millis(3 * 40 + 120));
    let log = fake.log.lock().unwrap();
    assert!(log[1].1 - log[0].1 >= Duration::from_millis(40));
    assert!(log[4].1 - log[3].1 >= Duration::from_millis(120));
  }

  #[tokio::test]
  async fn stops_at_the_first_failure() {
    let fake = Fake {
      fail_on: Some("key:Up".into()),
      ..Default::default()
    };
    let (_tx, rx) = watch::channel(false);
    let steps = vec![key("Home"), key("Up"), key("Select")];
    let out = execute_steps(&steps, 0, &fake, rx, |_, _| {}).await;
    assert_eq!(
      out,
      RunOutcome::Failed {
        step: 2,
        error: Msg::TvUnreachable
      }
    );
    assert_eq!(fake.done(), vec!["key:Home", "key:Up"]);
  }

  #[tokio::test]
  async fn cancel_interrupts_a_wait_and_skips_the_rest() {
    let fake = Fake::default();
    let (tx, rx) = watch::channel(false);
    let steps = vec![
      key("Home"),
      MacroStep::Wait { ms: MAX_WAIT_MS },
      key("Select"),
    ];
    tokio::spawn(async move {
      tokio::time::sleep(Duration::from_millis(60)).await;
      tx.send_replace(true);
      // Mantém o remetente vivo um pouco (o cancelamento não depende disso).
      tokio::time::sleep(Duration::from_millis(50)).await;
    });
    let start = Instant::now();
    let out = execute_steps(&steps, 0, &fake, rx, |_, _| {}).await;
    assert_eq!(out, RunOutcome::Cancelled);
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(fake.done(), vec!["key:Home"]);
  }

  #[tokio::test]
  async fn cancel_during_delay_and_before_start() {
    let fake = Fake {
      each_ms: 10,
      ..Default::default()
    };
    let (tx, rx) = watch::channel(false);
    let steps = vec![key("Up"); 10];
    let mut seen = 0;
    let canceller = tokio::spawn(async move {
      tokio::time::sleep(Duration::from_millis(150)).await;
      tx.send_replace(true);
      tx
    });
    let out = execute_steps(&steps, 50, &fake, rx, |n, _| seen = n).await;
    assert_eq!(out, RunOutcome::Cancelled);
    let done = fake.done().len();
    assert!((1..10).contains(&done), "executou {done}");
    assert!(seen <= done + 1);

    // Já cancelado: nada é executado.
    let tx = canceller.await.unwrap();
    let fake = Fake::default();
    let out = execute_steps(&steps, 0, &fake, tx.subscribe(), |_, _| {}).await;
    assert_eq!(out, RunOutcome::Cancelled);
    assert!(fake.done().is_empty());
  }

  #[tokio::test]
  async fn dropped_sender_never_cancels() {
    let fake = Fake::default();
    let (tx, rx) = watch::channel(false);
    drop(tx);
    let out = execute_steps(&[key("Up"), key("Down")], 5, &fake, rx, |_, _| {}).await;
    assert_eq!(out, RunOutcome::Completed);
    assert_eq!(fake.done().len(), 2);
  }

  #[test]
  fn one_run_per_device() {
    let runs = MacroRuns::default();
    let (id1, rx1) = runs.begin("S1", "m1", "Sala").unwrap();
    // Segunda execução na mesma TV é recusada; em outra TV, permitida.
    assert_eq!(
      runs.begin("S1", "m2", "Sala").unwrap_err(),
      Msg::MacroAlreadyRunning("Sala".into())
    );
    let (_id2, rx2) = runs.begin("S2", "m2", "Quarto").unwrap();
    assert_eq!(
      runs.list(),
      vec![
        RunningMacro {
          serial: "S1".into(),
          macro_id: "m1".into()
        },
        RunningMacro {
          serial: "S2".into(),
          macro_id: "m2".into()
        },
      ]
    );

    // Cancelar sinaliza só a execução daquela TV.
    assert!(runs.cancel("S1"));
    assert!(*rx1.borrow());
    assert!(!*rx2.borrow());
    assert!(!runs.cancel("S3"));

    // `finish` com outro id não remove; com o certo, libera a TV.
    runs.finish("S1", id1 + 100);
    assert_eq!(runs.list().len(), 2);
    runs.finish("S1", id1);
    assert_eq!(runs.list().len(), 1);
    assert!(runs.begin("S1", "m1", "Sala").is_ok());

    assert_eq!(runs.cancel_all(), 2);
    assert!(*rx2.borrow());
  }
}
