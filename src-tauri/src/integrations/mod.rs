//! [integrations] Integração com automação residencial (Home Assistant etc.).
//!
//! Duas portas de entrada, ambas **desligadas por padrão**:
//!
//! - **API local** ([`api`]): HTTP/JSON em `127.0.0.1:<porta>` (ou na rede
//!   local, se o usuário pedir), protegida por um token `Bearer`.
//! - **MQTT** ([`mqtt`]): publica o estado de cada TV, recebe comandos e,
//!   opcionalmente, anuncia entidades ao Home Assistant (MQTT discovery).
//!
//! Os dois usam a mesma camada de dispositivos ([`control`]): mesma validação
//! de comandos (teclas da lista do ECP, ids de app/macro) e mesmo estado.
//!
//! Cada serviço tem um "supervisor" (tarefa longa) que recebe a configuração
//! por um canal `watch`: ao mudar, ele encerra o serviço atual com calma e
//! sobe o novo, sem corrida entre o velho e o novo. O estado de cada serviço
//! fica em [`IntegrationsStatus`] (comando `get_integrations_status`, evento
//! `integrations-status`).
//!
//! Segredos (token e senha do MQTT) ficam em `settings.json`, como as demais
//! configurações; os `Debug` abaixo os mascaram para nunca irem ao log.

pub mod api;
pub mod control;
pub mod mqtt;

use std::fmt;
use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::watch;

use crate::i18n::{Msg, TrResult};
use crate::settings::{Settings, SettingsState};

/// Evento emitido (com [`IntegrationsStatus`]) quando o estado de um serviço muda.
pub const STATUS_EVENT: &str = "integrations-status";

pub const DEFAULT_API_PORT: u16 = 8765;
pub const DEFAULT_MQTT_PORT: u16 = 1883;
pub const DEFAULT_BASE_TOPIC: &str = "rokudeck";
/// Bytes aleatórios do token (32 → 43 caracteres base64url).
const TOKEN_BYTES: usize = 32;

// ---------------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------------

/// API HTTP local (`settings.localApi`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LocalApiSettings {
  pub enabled: bool,
  pub port: u16,
  /// `false`: só `127.0.0.1`; `true`: todas as interfaces (`0.0.0.0`).
  pub bind_lan: bool,
  /// Gerado ao ativar pela primeira vez (ver [`generate_token`]).
  pub token: String,
}

impl Default for LocalApiSettings {
  fn default() -> Self {
    Self {
      enabled: false,
      port: DEFAULT_API_PORT,
      bind_lan: false,
      token: String::new(),
    }
  }
}

impl fmt::Debug for LocalApiSettings {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("LocalApiSettings")
      .field("enabled", &self.enabled)
      .field("port", &self.port)
      .field("bind_lan", &self.bind_lan)
      .field("token", &mask(&self.token))
      .finish()
  }
}

impl LocalApiSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.port < 1024 {
      return Err(Msg::IntegrationInvalidPort);
    }
    if !self.token.is_empty() && !valid_token(&self.token) {
      return Err(Msg::IntegrationInvalidToken);
    }
    Ok(())
  }

  /// Ligada e com token: o servidor deve estar no ar.
  pub fn active(&self) -> bool {
    self.enabled && !self.token.is_empty()
  }
}

/// Cliente MQTT (`settings.mqtt`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MqttSettings {
  pub enabled: bool,
  /// Nome ou IP do broker (sem `mqtt://`).
  pub host: String,
  pub port: u16,
  pub username: String,
  /// Guardada em `settings.json` (como o resto); nunca vai para o log.
  pub password: String,
  pub tls: bool,
  pub base_topic: String,
  /// Anunciar entidades ao Home Assistant (configs retidas em `homeassistant/...`).
  pub ha_discovery: bool,
}

impl Default for MqttSettings {
  fn default() -> Self {
    Self {
      enabled: false,
      host: String::new(),
      port: DEFAULT_MQTT_PORT,
      username: String::new(),
      password: String::new(),
      tls: false,
      base_topic: DEFAULT_BASE_TOPIC.into(),
      ha_discovery: true,
    }
  }
}

impl fmt::Debug for MqttSettings {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("MqttSettings")
      .field("enabled", &self.enabled)
      .field("host", &self.host)
      .field("port", &self.port)
      .field("username", &self.username)
      .field("password", &mask(&self.password))
      .field("tls", &self.tls)
      .field("base_topic", &self.base_topic)
      .field("ha_discovery", &self.ha_discovery)
      .finish()
  }
}

impl MqttSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.port == 0 {
      return Err(Msg::IntegrationInvalidPort);
    }
    let host = self.host.trim();
    if host.is_empty() {
      if self.enabled {
        return Err(Msg::MqttHostRequired);
      }
    } else if !mqtt::valid_host(host) {
      return Err(Msg::MqttInvalidHost);
    }
    if !mqtt::valid_base_topic(&self.base_topic) {
      return Err(Msg::MqttInvalidBaseTopic);
    }
    if self.username.chars().count() > 128 || self.password.chars().count() > 256 {
      return Err(Msg::MqttFieldTooLong);
    }
    Ok(())
  }

  /// Ligado e com broker: a sessão deve estar ativa.
  pub fn active(&self) -> bool {
    self.enabled && !self.host.trim().is_empty()
  }
}

fn mask(secret: &str) -> &'static str {
  if secret.is_empty() { "" } else { "***" }
}

// ---------------------------------------------------------------------------
// Token
// ---------------------------------------------------------------------------

/// Token novo: 32 bytes do gerador do sistema, em base64url sem `=`.
pub fn generate_token() -> String {
  let mut buf = [0u8; TOKEN_BYTES];
  getrandom::fill(&mut buf).expect("gerador de números aleatórios do sistema indisponível");
  base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
}

/// 32 a 128 caracteres base64url.
pub fn valid_token(token: &str) -> bool {
  (32..=128).contains(&token.len())
    && token
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Comparação em tempo constante (para o mesmo tamanho): não para no
/// primeiro byte diferente, para não vazar o token por medição de tempo.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
  if a.len() != b.len() {
    return false;
  }
  let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
  std::hint::black_box(diff) == 0
}

// ---------------------------------------------------------------------------
// Estado
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceState {
  /// Desligado nas configurações.
  #[default]
  Off,
  /// Abrindo a porta / conectando ao broker.
  Starting,
  /// No ar / conectado.
  Running,
  /// Falhou (porta em uso, broker fora...). O MQTT tenta de novo sozinho.
  Error,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
  pub state: ServiceState,
  /// API: `127.0.0.1:8765`; MQTT: `broker:1883`.
  pub address: Option<String>,
  /// Texto no idioma do usuário quando `state = error`.
  pub error: Option<String>,
}

impl ServiceStatus {
  pub fn off() -> Self {
    Self::default()
  }
  pub fn starting(address: String) -> Self {
    Self {
      state: ServiceState::Starting,
      address: Some(address),
      error: None,
    }
  }
  pub fn running(address: String) -> Self {
    Self {
      state: ServiceState::Running,
      address: Some(address),
      error: None,
    }
  }
  pub fn error(address: String, error: String) -> Self {
    Self {
      state: ServiceState::Error,
      address: Some(address),
      error: Some(error),
    }
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationsStatus {
  pub local_api: ServiceStatus,
  pub mqtt: ServiceStatus,
}

/// Qual serviço mudou de estado.
#[derive(Debug, Clone, Copy)]
pub enum Service {
  LocalApi,
  Mqtt,
}

/// Estado gerenciado pelo Tauri (registrado em [`init`]).
pub struct IntegrationsState {
  status: Mutex<IntegrationsStatus>,
  api_tx: watch::Sender<LocalApiSettings>,
  mqtt_tx: watch::Sender<MqttSettings>,
}

impl IntegrationsState {
  pub fn status(&self) -> IntegrationsStatus {
    self.status.lock().map(|s| s.clone()).unwrap_or_default()
  }
}

/// Atualiza o estado de um serviço e emite [`STATUS_EVENT`] se mudou.
pub fn set_status(app: &AppHandle, service: Service, next: ServiceStatus) {
  let state = app.state::<IntegrationsState>();
  let snapshot = {
    let Ok(mut s) = state.status.lock() else {
      return;
    };
    let slot = match service {
      Service::LocalApi => &mut s.local_api,
      Service::Mqtt => &mut s.mqtt,
    };
    if *slot == next {
      return;
    }
    *slot = next;
    s.clone()
  };
  if let Err(e) = app.emit(STATUS_EVENT, snapshot) {
    log::warn!("falha ao emitir {STATUS_EVENT}: {e}");
  }
}

/// Espera a configuração ficar diferente de `current`. `Err` quando o
/// emissor foi descartado (app encerrando).
pub(crate) async fn config_changed<T: PartialEq>(
  rx: &mut watch::Receiver<T>,
  current: &T,
) -> Result<(), watch::error::RecvError> {
  loop {
    rx.changed().await?;
    if *rx.borrow_and_update() != *current {
      return Ok(());
    }
  }
}

// ---------------------------------------------------------------------------
// Integração com o app
// ---------------------------------------------------------------------------

/// Grava um token novo nas configurações (emite `settings-changed`; o
/// servidor reinicia sozinho com o token novo).
fn save_new_token(app: &AppHandle) -> Result<Settings, String> {
  let patch = json!({ "localApi": { "token": generate_token() } });
  crate::settings::update_settings(app.clone(), app.state::<SettingsState>(), patch)
}

/// Registra o estado e sobe os supervisores (chamado no `setup`).
pub fn init(app: &AppHandle) {
  let cfg = app.state::<SettingsState>().get();
  let (api_tx, api_rx) = watch::channel(cfg.local_api.clone());
  let (mqtt_tx, mqtt_rx) = watch::channel(cfg.mqtt.clone());
  app.manage(IntegrationsState {
    status: Mutex::new(IntegrationsStatus::default()),
    api_tx,
    mqtt_tx,
  });
  tauri::async_runtime::spawn(api::supervise(app.clone(), api_rx));
  tauri::async_runtime::spawn(mqtt::supervise(app.clone(), mqtt_rx));
  // Ativada sem token (settings.json editado à mão): gera agora.
  if cfg.local_api.enabled
    && cfg.local_api.token.is_empty()
    && let Err(e) = save_new_token(app)
  {
    log::warn!("API local: falha ao gerar o token: {e}");
  }
}

/// Repassa a configuração nova aos supervisores; ao ativar a API sem token,
/// gera um (primeira ativação).
pub fn on_settings_changed(app: &AppHandle, _old: &Settings, new: &Settings) {
  if new.local_api.enabled && new.local_api.token.is_empty() {
    // Salvar chama `on_settings_changed` de novo, já com o token.
    match save_new_token(app) {
      Ok(_) => return,
      Err(e) => log::warn!("API local: falha ao gerar o token: {e}"),
    }
  }
  let state = app.state::<IntegrationsState>();
  state.api_tx.send_if_modified(|cur| {
    let changed = *cur != new.local_api;
    if changed {
      *cur = new.local_api.clone();
    }
    changed
  });
  state.mqtt_tx.send_if_modified(|cur| {
    let changed = *cur != new.mqtt;
    if changed {
      *cur = new.mqtt.clone();
    }
    changed
  });
}

// ---------------------------------------------------------------------------
// Comandos
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_integrations_status(state: State<'_, IntegrationsState>) -> IntegrationsStatus {
  state.status()
}

/// "Gerar novo token": o antigo para de valer na hora.
#[tauri::command]
pub fn regenerate_local_api_token(app: AppHandle) -> Result<Settings, String> {
  save_new_token(&app)
}

/// "Testar conexão": conecta ao broker salvo nas configurações e desconecta.
#[tauri::command]
pub async fn test_mqtt_connection(settings: State<'_, SettingsState>) -> Result<(), String> {
  let lang = settings.lang();
  let cfg = settings.get().mqtt;
  if cfg.host.trim().is_empty() {
    return Err(Msg::MqttHostRequired.tr(lang));
  }
  mqtt::test_connection(&cfg).await.tr_err(lang)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::apply_patch;

  #[test]
  fn defaults_are_off() {
    let s = Settings::default();
    assert!(!s.local_api.enabled && !s.local_api.bind_lan);
    assert_eq!(s.local_api.port, 8765);
    assert!(s.local_api.token.is_empty());
    assert!(!s.mqtt.enabled && !s.mqtt.tls && s.mqtt.ha_discovery);
    assert_eq!(s.mqtt.port, 1883);
    assert_eq!(s.mqtt.base_topic, "rokudeck");
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["localApi"]["bindLan"], json!(false));
    assert_eq!(v["mqtt"]["baseTopic"], json!("rokudeck"));
    assert_eq!(v["mqtt"]["haDiscovery"], json!(true));
  }

  #[test]
  fn token_generation() {
    let a = generate_token();
    let b = generate_token();
    assert_eq!(a.len(), 43);
    assert_ne!(a, b);
    assert!(valid_token(&a) && valid_token(&b));
    assert!(!valid_token("short"));
    assert!(!valid_token(&"a".repeat(129)));
    assert!(!valid_token(&format!("{}+/", "a".repeat(40))));
  }

  #[test]
  fn constant_time_comparison() {
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"ab"));
    assert!(!constant_time_eq(b"", b"a"));
    assert!(constant_time_eq(b"", b""));
  }

  #[test]
  fn secrets_are_masked_in_debug() {
    let s = Settings {
      local_api: LocalApiSettings {
        token: "supersecrettokensupersecrettoken1234".into(),
        ..Default::default()
      },
      mqtt: MqttSettings {
        password: "hunter2".into(),
        ..Default::default()
      },
      ..Default::default()
    };
    let dbg = format!("{s:?}");
    assert!(!dbg.contains("supersecret") && !dbg.contains("hunter2"));
    assert!(dbg.contains("***"));
  }

  #[test]
  fn settings_validation() {
    let cur = Settings::default();
    // Porta da API: 1024..=65535; fora do u16 o serde recusa.
    assert!(apply_patch(&cur, json!({ "localApi": { "port": 9000 } })).is_ok());
    assert_eq!(
      apply_patch(&cur, json!({ "localApi": { "port": 80 } })),
      Err(Msg::IntegrationInvalidPort)
    );
    assert!(apply_patch(&cur, json!({ "localApi": { "port": 70000 } })).is_err());
    assert_eq!(
      apply_patch(&cur, json!({ "localApi": { "token": "abc" } })),
      Err(Msg::IntegrationInvalidToken)
    );
    let tok = generate_token();
    assert!(
      apply_patch(
        &cur,
        json!({ "localApi": { "enabled": true, "token": tok } })
      )
      .is_ok()
    );

    // MQTT: broker obrigatório só quando ligado; host e tópico validados.
    assert_eq!(
      apply_patch(&cur, json!({ "mqtt": { "enabled": true } })),
      Err(Msg::MqttHostRequired)
    );
    assert!(
      apply_patch(
        &cur,
        json!({ "mqtt": { "enabled": true, "host": "192.168.1.10" } })
      )
      .is_ok()
    );
    assert!(apply_patch(&cur, json!({ "mqtt": { "host": "broker.local" } })).is_ok());
    assert_eq!(
      apply_patch(&cur, json!({ "mqtt": { "host": "mqtt://broker" } })),
      Err(Msg::MqttInvalidHost)
    );
    assert_eq!(
      apply_patch(&cur, json!({ "mqtt": { "port": 0 } })),
      Err(Msg::IntegrationInvalidPort)
    );
    assert_eq!(
      apply_patch(&cur, json!({ "mqtt": { "baseTopic": "casa/#" } })),
      Err(Msg::MqttInvalidBaseTopic)
    );
    assert_eq!(
      apply_patch(&cur, json!({ "mqtt": { "password": "x".repeat(300) } })),
      Err(Msg::MqttFieldTooLong)
    );
    assert!(apply_patch(&cur, json!({ "mqtt": { "baseTopic": "casa/sala" } })).is_ok());
  }

  #[test]
  fn active_flags() {
    let mut api = LocalApiSettings::default();
    assert!(!api.active());
    api.enabled = true;
    assert!(!api.active(), "sem token não sobe");
    api.token = generate_token();
    assert!(api.active());
    let mut m = MqttSettings {
      enabled: true,
      ..Default::default()
    };
    assert!(!m.active());
    m.host = " ".into();
    assert!(!m.active());
    m.host = "broker".into();
    assert!(m.active());
  }

  #[test]
  fn status_shapes() {
    let st = IntegrationsStatus {
      local_api: ServiceStatus::running("127.0.0.1:8765".into()),
      mqtt: ServiceStatus::error("broker:1883".into(), "x".into()),
    };
    let v = serde_json::to_value(&st).unwrap();
    assert_eq!(v["localApi"]["state"], json!("running"));
    assert_eq!(v["localApi"]["address"], json!("127.0.0.1:8765"));
    assert_eq!(v["mqtt"]["state"], json!("error"));
    assert_eq!(v["mqtt"]["error"], json!("x"));
    assert_eq!(
      serde_json::to_value(ServiceStatus::off()).unwrap()["state"],
      json!("off")
    );
    assert_eq!(
      ServiceStatus::starting("a".into()).state,
      ServiceState::Starting
    );
  }

  #[tokio::test]
  async fn config_changed_ignores_identical_values() {
    let (tx, mut rx) = watch::channel(1);
    let cur = *rx.borrow_and_update();
    tx.send_replace(1); // igual: não conta
    tx.send_replace(2);
    config_changed(&mut rx, &cur).await.unwrap();
    assert_eq!(*rx.borrow(), 2);
    drop(tx);
    assert!(config_changed(&mut rx, &2).await.is_err());
  }
}
