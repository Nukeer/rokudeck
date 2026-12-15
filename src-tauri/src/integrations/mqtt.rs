//! Cliente MQTT (rumqttc) com Home Assistant discovery. Contrato em `docs/api.md`.
//!
//! Tópicos (`<base>` = `mqtt.baseTopic`, `<id>` = serial da TV só com
//! `[A-Za-z0-9_-]`):
//!
//! - `<base>/status`: `online` / `offline` (retido; `offline` é o LWT).
//! - `<base>/<id>/availability`: `online` / `offline` conforme a TV responde (retido).
//! - `<base>/<id>/state`: JSON do estado (retido), publicado quando muda.
//! - `<base>/<id>/command/{key,launch,power,macro}`: comandos recebidos
//!   (payload em texto: `Home`, `12`, `on`/`off`, id da macro), com a mesma
//!   validação da API local.
//!
//! Home Assistant (se `haDiscovery`): configs retidas em
//! `homeassistant/<componente>/rokudeck_<id>/<objeto>/config` — `sensor`
//! (app ativo), `binary_sensor` (ligada), `switch` (ligar/desligar) e
//! `button` para teclas comuns. Desligar o MQTT ou o discovery apaga as
//! configs (payload vazio retido) antes de desconectar.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use rumqttc::{
  AsyncClient, ConnectReturnCode, ConnectionError, Event, LastWill, MqttOptions, Packet, QoS,
  TlsConfiguration, Transport,
};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use tokio::sync::{mpsc, watch};

use super::control::{self, AppControl, Command, DeviceControl, TvState};
use super::{MqttSettings, Service, ServiceStatus, config_changed, set_status};
use crate::i18n::Msg;
use crate::settings::SettingsState;

/// Intervalo de leitura do estado das TVs (só com o MQTT ligado e conectado).
const POLL: Duration = Duration::from_secs(5);
const TEST_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
pub const DISCOVERY_PREFIX: &str = "homeassistant";

/// Teclas com um `button` no Home Assistant: (tecla do ECP, objeto, nome, ícone).
pub const HA_BUTTONS: &[(&str, &str, &str, &str)] = &[
  ("Home", "home", "Home", "mdi:home"),
  ("Back", "back", "Back", "mdi:arrow-left"),
  (
    "Select",
    "select",
    "OK",
    "mdi:checkbox-blank-circle-outline",
  ),
  ("Up", "up", "Up", "mdi:chevron-up"),
  ("Down", "down", "Down", "mdi:chevron-down"),
  ("Left", "left", "Left", "mdi:chevron-left"),
  ("Right", "right", "Right", "mdi:chevron-right"),
  ("Play", "play", "Play/Pause", "mdi:play-pause"),
  ("VolumeUp", "volume_up", "Volume up", "mdi:volume-plus"),
  (
    "VolumeDown",
    "volume_down",
    "Volume down",
    "mdi:volume-minus",
  ),
  ("VolumeMute", "volume_mute", "Mute", "mdi:volume-mute"),
];

// ---------------------------------------------------------------------------
// Validação e tópicos (funções puras)
// ---------------------------------------------------------------------------

/// Nome ou IP do broker: sem esquema, espaços ou barras.
pub fn valid_host(host: &str) -> bool {
  !host.is_empty()
    && host.len() <= 253
    && host
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']'))
    && !host.contains("://")
    && !host.starts_with(['.', '-'])
}

/// Tópico base: 1 a 64 caracteres `[A-Za-z0-9_-/]`, sem `/` nas pontas nem `//`.
pub fn valid_base_topic(base: &str) -> bool {
  !base.is_empty()
    && base.len() <= 64
    && base
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'/'))
    && !base.starts_with('/')
    && !base.ends_with('/')
    && !base.contains("//")
}

/// Serial como segmento de tópico/identificador: outros caracteres viram `_`.
pub fn topic_id(serial: &str) -> String {
  serial
    .chars()
    .take(64)
    .map(|c| {
      if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
        c
      } else {
        '_'
      }
    })
    .collect()
}

pub fn status_topic(base: &str) -> String {
  format!("{base}/status")
}
pub fn availability_topic(base: &str, id: &str) -> String {
  format!("{base}/{id}/availability")
}
pub fn state_topic(base: &str, id: &str) -> String {
  format!("{base}/{id}/state")
}
pub fn command_topic(base: &str, id: &str, kind: &str) -> String {
  format!("{base}/{id}/command/{kind}")
}
/// Filtro da assinatura de comandos.
pub fn command_filter(base: &str) -> String {
  format!("{base}/+/command/+")
}

/// `<base>/<id>/command/<kind>` → `(id, kind)`.
pub fn parse_command_topic<'a>(base: &str, topic: &'a str) -> Option<(&'a str, &'a str)> {
  let rest = topic.strip_prefix(base)?.strip_prefix('/')?;
  let mut parts = rest.split('/');
  let (id, cmd, kind) = (parts.next()?, parts.next()?, parts.next()?);
  if parts.next().is_some() || cmd != "command" || id.is_empty() || kind.is_empty() {
    return None;
  }
  Some((id, kind))
}

/// Payload de um comando (texto UTF-8) → [`Command`] validado.
pub fn parse_command(kind: &str, payload: &[u8]) -> Result<Command, Msg> {
  if payload.len() > control::MAX_COMMAND_LEN {
    return Err(Msg::MqttInvalidCommand(kind.chars().take(32).collect()));
  }
  let text = std::str::from_utf8(payload)
    .map_err(|_| Msg::MqttInvalidCommand(kind.chars().take(32).collect()))?;
  Command::parse(kind, text)
}

/// Dados de uma TV para o discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryDevice {
  pub serial: String,
  pub name: String,
  pub model: String,
}

/// Configs do Home Assistant de uma TV: `(tópico, payload)`.
pub fn discovery_configs(
  base: &str,
  d: &DiscoveryDevice,
  sw_version: &str,
) -> Vec<(String, Value)> {
  let id = topic_id(&d.serial);
  let node = format!("rokudeck_{id}");
  let device = json!({
    "identifiers": [node],
    "name": d.name,
    "model": d.model,
    "manufacturer": "Roku",
    "serial_number": d.serial,
  });
  let availability = json!([
    { "topic": status_topic(base) },
    { "topic": availability_topic(base, &id) },
  ]);
  let origin = json!({
    "name": "RokuDeck",
    "sw_version": sw_version,
    "support_url": "https://github.com/Nukeer/rokudeck",
  });
  let state = state_topic(base, &id);
  let common = |object: &str, name: &str| {
    json!({
      "unique_id": format!("{node}_{object}"),
      "object_id": format!("{node}_{object}"),
      "name": name,
      "device": device,
      "availability": availability,
      "availability_mode": "all",
      "origin": origin,
    })
  };
  let topic = |component: &str, object: &str| {
    format!("{DISCOVERY_PREFIX}/{component}/{node}/{object}/config")
  };
  let mut out = Vec::new();

  let mut app = common("app", "App");
  merge(
    &mut app,
    json!({
      "state_topic": state,
      "value_template": "{{ value_json.app | default('', true) }}",
      "icon": "mdi:application",
    }),
  );
  out.push((topic("sensor", "app"), app));

  let mut power = common("power", "Power");
  merge(
    &mut power,
    json!({
      "state_topic": state,
      "value_template": "{{ value_json.power }}",
      "payload_on": "on",
      "payload_off": "off",
      "device_class": "power",
    }),
  );
  out.push((topic("binary_sensor", "power"), power));

  let mut switch = common("power_switch", "TV");
  merge(
    &mut switch,
    json!({
      "state_topic": state,
      "value_template": "{{ value_json.power }}",
      "command_topic": command_topic(base, &id, "power"),
      "payload_on": "on",
      "payload_off": "off",
      "state_on": "on",
      "state_off": "off",
      "icon": "mdi:television",
    }),
  );
  out.push((topic("switch", "power"), switch));

  for (key, object, name, icon) in HA_BUTTONS {
    let mut b = common(object, name);
    merge(
      &mut b,
      json!({
        "command_topic": command_topic(base, &id, "key"),
        "payload_press": key,
        "icon": icon,
      }),
    );
    out.push((topic("button", object), b));
  }
  out
}

fn merge(base: &mut Value, extra: Value) {
  if let (Value::Object(b), Value::Object(e)) = (base, extra) {
    b.extend(e);
  }
}

// ---------------------------------------------------------------------------
// Conexão
// ---------------------------------------------------------------------------

fn random_suffix() -> String {
  let mut buf = [0u8; 4];
  let _ = getrandom::fill(&mut buf);
  buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// Opções de conexão. `will`: publica `offline` em `<base>/status` se a
/// conexão cair sem aviso.
pub fn options(cfg: &MqttSettings, client_id: &str, will: bool) -> MqttOptions {
  let mut o = MqttOptions::new(client_id, cfg.host.trim(), cfg.port);
  o.set_keep_alive(Duration::from_secs(30));
  o.set_max_packet_size(256 * 1024, 64 * 1024);
  if !cfg.username.is_empty() {
    o.set_credentials(cfg.username.clone(), cfg.password.clone());
  }
  if cfg.tls {
    o.set_transport(Transport::Tls(TlsConfiguration::Native));
  }
  if will {
    o.set_last_will(LastWill::new(
      status_topic(&cfg.base_topic),
      "offline",
      QoS::AtLeastOnce,
      true,
    ));
  }
  o
}

/// Erro de conexão → [`Msg`] (sem a senha: o rumqttc não a inclui).
pub fn connection_error(e: &ConnectionError) -> Msg {
  match e {
    ConnectionError::ConnectionRefused(
      ConnectReturnCode::BadUserNamePassword | ConnectReturnCode::NotAuthorized,
    ) => Msg::MqttAuthFailed,
    ConnectionError::NetworkTimeout => Msg::MqttTimeout,
    other => Msg::MqttConnectFailed(other.to_string()),
  }
}

/// Conecta, espera o CONNACK e desconecta ("Testar conexão").
pub async fn test_connection(cfg: &MqttSettings) -> Result<(), Msg> {
  let id = format!("rokudeck-test-{}", random_suffix());
  let (client, mut eventloop) = AsyncClient::new(options(cfg, &id, false), 10);
  let wait = async {
    loop {
      match eventloop.poll().await {
        Ok(Event::Incoming(Packet::ConnAck(_))) => return Ok(()),
        Ok(_) => {}
        Err(e) => return Err(connection_error(&e)),
      }
    }
  };
  let result = tokio::time::timeout(TEST_TIMEOUT, wait)
    .await
    .unwrap_or(Err(Msg::MqttTimeout));
  if result.is_ok() {
    let _ = client.disconnect().await;
    let _ = tokio::time::timeout(Duration::from_secs(1), eventloop.poll()).await;
  }
  result
}

/// Eventos do laço de rede para a sessão.
enum NetEvent {
  Connected,
  Publish(String, Vec<u8>),
  /// (erro, próxima tentativa em)
  Error(Msg, Duration),
}

/// Laço de rede: o rumqttc reconecta a cada `poll` depois de um erro; aqui
/// só espaçamos as tentativas (1 s, 2 s, 4 s... até 60 s).
async fn pump(mut eventloop: rumqttc::EventLoop, tx: mpsc::Sender<NetEvent>) {
  let mut backoff = Duration::from_secs(1);
  loop {
    let ev = match eventloop.poll().await {
      Ok(Event::Incoming(Packet::ConnAck(ack))) if ack.code == ConnectReturnCode::Success => {
        backoff = Duration::from_secs(1);
        NetEvent::Connected
      }
      Ok(Event::Incoming(Packet::Publish(p))) => NetEvent::Publish(p.topic, p.payload.to_vec()),
      Ok(_) => continue,
      Err(e) => {
        let ev = NetEvent::Error(connection_error(&e), backoff);
        if tx.send(ev).await.is_err() {
          return;
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(MAX_BACKOFF);
        continue;
      }
    };
    if tx.send(ev).await.is_err() {
      return;
    }
  }
}

/// Estado de uma sessão conectada.
struct Session {
  client: AsyncClient,
  base: String,
  discovery: bool,
  /// Último estado publicado por id de tópico.
  last: HashMap<String, TvState>,
  /// Configs de discovery publicadas (para apagar ao desligar).
  configs: HashSet<String>,
  /// id de tópico → serial real.
  serials: HashMap<String, String>,
}

impl Session {
  async fn publish(&self, topic: String, payload: impl Into<Vec<u8>>, retain: bool) {
    if let Err(e) = self
      .client
      .publish(topic, QoS::AtLeastOnce, retain, payload.into())
      .await
    {
      log::warn!("MQTT: falha ao publicar: {e}");
    }
  }

  async fn on_connected(&mut self) {
    self.last.clear();
    self.publish(status_topic(&self.base), "online", true).await;
    if let Err(e) = self
      .client
      .subscribe(command_filter(&self.base), QoS::AtLeastOnce)
      .await
    {
      log::warn!("MQTT: falha ao assinar os comandos: {e}");
    }
  }

  /// Lê o estado das TVs conhecidas e publica o que mudou (e o discovery de
  /// TVs novas).
  async fn poll(&mut self, control: &AppControl) {
    let known = match control.known() {
      Ok(k) => k,
      Err(e) => {
        log::warn!("MQTT: {e:?}");
        return;
      }
    };
    let states = futures::future::join_all(known.iter().map(|d| control.state(&d.serial))).await;
    for (d, st) in known.iter().zip(states) {
      let id = topic_id(&d.serial);
      self.serials.insert(id.clone(), d.serial.clone());
      if self.discovery {
        let dev = DiscoveryDevice {
          serial: d.serial.clone(),
          name: control::display_name(&control.app, d),
          model: d.model.clone(),
        };
        for (topic, payload) in discovery_configs(&self.base, &dev, env!("CARGO_PKG_VERSION")) {
          if self.configs.insert(topic.clone()) {
            self.publish(topic, payload.to_string(), true).await;
          }
        }
      }
      let Ok(st) = st else { continue };
      if self.last.get(&id) == Some(&st) {
        continue;
      }
      let avail = if st.online { "online" } else { "offline" };
      self
        .publish(availability_topic(&self.base, &id), avail, true)
        .await;
      if let Ok(json) = serde_json::to_string(&st) {
        self.publish(state_topic(&self.base, &id), json, true).await;
      }
      self.last.insert(id, st);
    }
  }

  /// Apaga as configs de discovery publicadas (payload vazio retido).
  async fn remove_discovery(&mut self) {
    for topic in std::mem::take(&mut self.configs) {
      self.publish(topic, Vec::new(), true).await;
    }
  }
}

/// Supervisor: mantém uma sessão por configuração ativa; ao mudar, encerra
/// a atual (limpando o discovery se ele foi desligado) e abre a nova.
pub async fn supervise(app: AppHandle, mut rx: watch::Receiver<MqttSettings>) {
  loop {
    let cfg = rx.borrow_and_update().clone();
    if !cfg.active() {
      set_status(&app, Service::Mqtt, ServiceStatus::off());
      if config_changed(&mut rx, &cfg).await.is_err() {
        return;
      }
      continue;
    }
    if run_session(&app, &cfg, &mut rx).await.is_err() {
      return;
    }
  }
}

/// Uma sessão até a configuração mudar. `Err` quando o app está encerrando.
async fn run_session(
  app: &AppHandle,
  cfg: &MqttSettings,
  rx: &mut watch::Receiver<MqttSettings>,
) -> Result<(), ()> {
  let address = format!("{}:{}", cfg.host.trim(), cfg.port);
  set_status(app, Service::Mqtt, ServiceStatus::starting(address.clone()));
  let client_id = format!("rokudeck-{}", random_suffix());
  let (client, eventloop) = AsyncClient::new(options(cfg, &client_id, true), 64);
  let (tx, mut net) = mpsc::channel(64);
  let pump_task = tokio::spawn(pump(eventloop, tx));
  let control = AppControl { app: app.clone() };
  let mut s = Session {
    client,
    base: cfg.base_topic.clone(),
    discovery: cfg.ha_discovery,
    last: HashMap::new(),
    configs: HashSet::new(),
    serials: HashMap::new(),
  };
  let mut connected = false;
  let mut tick = tokio::time::interval(POLL);
  tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
  log::info!("MQTT: conectando a {address} (TLS: {})", cfg.tls);

  let closing = loop {
    tokio::select! {
      r = config_changed(rx, cfg) => break r.is_err(),
      ev = net.recv() => match ev {
        Some(NetEvent::Connected) => {
          log::info!("MQTT: conectado a {address}");
          connected = true;
          set_status(app, Service::Mqtt, ServiceStatus::running(address.clone()));
          s.on_connected().await;
          s.poll(&control).await;
        }
        Some(NetEvent::Publish(topic, payload)) => {
          handle_command(&s, &control, &topic, &payload);
        }
        Some(NetEvent::Error(msg, retry)) => {
          if connected {
            log::warn!("MQTT: conexão perdida com {address}: {msg:?}");
          }
          connected = false;
          let lang = app.state::<SettingsState>().lang();
          log::debug!("MQTT: nova tentativa em {}s", retry.as_secs());
          set_status(app, Service::Mqtt, ServiceStatus::error(address.clone(), msg.tr(lang)));
        }
        None => {
          // O laço de rede terminou (não deveria): espera uma mudança.
          set_status(app, Service::Mqtt, ServiceStatus::error(address.clone(), Msg::MqttConnectFailed("stopped".into()).tr(app.state::<SettingsState>().lang())));
          break config_changed(rx, cfg).await.is_err();
        }
      },
      _ = tick.tick(), if connected => s.poll(&control).await,
    }
  };

  // Encerramento: apaga o discovery se ele não continua, avisa "offline" e
  // desconecta. O laço de rede continua rodando para enviar tudo isso.
  if connected {
    let next = rx.borrow().clone();
    let keep_discovery = !closing && next.active() && next.ha_discovery && next.host == cfg.host;
    if s.discovery && !keep_discovery {
      s.remove_discovery().await;
    }
    s.publish(status_topic(&s.base), "offline", true).await;
    let _ = s.client.disconnect().await;
    let drain = async { while net.recv().await.is_some() {} };
    let _ = tokio::time::timeout(Duration::from_secs(2), drain).await;
  }
  pump_task.abort();
  log::info!("MQTT: desconectado de {address}");
  if closing { Err(()) } else { Ok(()) }
}

/// Valida e executa um comando recebido (em segundo plano: a TV pode demorar).
fn handle_command(s: &Session, control: &AppControl, topic: &str, payload: &[u8]) {
  let Some((id, kind)) = parse_command_topic(&s.base, topic) else {
    return;
  };
  let cmd = match parse_command(kind, payload) {
    Ok(c) => c,
    Err(e) => {
      log::warn!("MQTT: comando recusado em {topic}: {e:?}");
      return;
    }
  };
  let serial = s.serials.get(id).cloned().unwrap_or_else(|| id.to_string());
  let control = control.clone();
  tauri::async_runtime::spawn(async move {
    if let Err(e) = control::execute(&control, &serial, &cmd).await {
      log::warn!("MQTT: comando {cmd:?} em {serial} falhou: {e:?}");
    }
  });
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn host_and_topic_validation() {
    for ok in [
      "broker",
      "192.168.1.10",
      "mqtt.casa.local",
      "[::1]",
      "my_broker",
    ] {
      assert!(valid_host(ok), "{ok}");
    }
    for bad in ["", "mqtt://broker", "a b", "broker/x", "-x", ".x"] {
      assert!(!valid_host(bad), "{bad}");
    }
    for ok in ["rokudeck", "casa/sala", "a-b_c"] {
      assert!(valid_base_topic(ok), "{ok}");
    }
    for bad in ["", "/x", "x/", "a//b", "a/+", "a/#", "a b", &"a".repeat(65)] {
      assert!(!valid_base_topic(bad), "{bad}");
    }
  }

  #[test]
  fn topics() {
    assert_eq!(topic_id("X004-00 AB/C"), "X004-00_AB_C");
    assert_eq!(status_topic("rokudeck"), "rokudeck/status");
    assert_eq!(availability_topic("r", "S1"), "r/S1/availability");
    assert_eq!(state_topic("casa/tv", "S1"), "casa/tv/S1/state");
    assert_eq!(command_topic("r", "S1", "key"), "r/S1/command/key");
    assert_eq!(command_filter("r"), "r/+/command/+");
    assert_eq!(
      parse_command_topic("casa/tv", "casa/tv/S1/command/power"),
      Some(("S1", "power"))
    );
    assert_eq!(parse_command_topic("r", "r/S1/state"), None);
    assert_eq!(parse_command_topic("r", "r/S1/command/key/x"), None);
    assert_eq!(parse_command_topic("r", "rx/S1/command/key"), None);
    assert_eq!(parse_command_topic("r", "r//command/key"), None);
  }

  #[test]
  fn command_payloads() {
    assert_eq!(parse_command("key", b"Home"), Ok(Command::Key("Home")));
    assert_eq!(parse_command("power", b"ON"), Ok(Command::Power(true)));
    assert_eq!(
      parse_command("launch", b"12\n"),
      Ok(Command::Launch("12".into()))
    );
    assert_eq!(
      parse_command("macro", b"m1"),
      Ok(Command::Macro("m1".into()))
    );
    assert!(parse_command("key", b"Explode").is_err());
    assert!(parse_command("key", &[0xff, 0xfe]).is_err());
    assert!(parse_command("launch", &[b'1'; 500]).is_err());
    assert!(parse_command("shutdown", b"now").is_err());
  }

  #[test]
  fn discovery_payload_shape() {
    let d = DiscoveryDevice {
      serial: "X00400ABC".into(),
      name: "TV da Sala".into(),
      model: "50U6125".into(),
    };
    let configs = discovery_configs("rokudeck", &d, "0.3.0");
    assert_eq!(configs.len(), 3 + HA_BUTTONS.len());
    let topics: Vec<&str> = configs.iter().map(|(t, _)| t.as_str()).collect();
    assert!(topics.contains(&"homeassistant/sensor/rokudeck_X00400ABC/app/config"));
    assert!(topics.contains(&"homeassistant/binary_sensor/rokudeck_X00400ABC/power/config"));
    assert!(topics.contains(&"homeassistant/switch/rokudeck_X00400ABC/power/config"));
    assert!(topics.contains(&"homeassistant/button/rokudeck_X00400ABC/home/config"));
    // Nada de media_player (não existe no MQTT discovery).
    assert!(!topics.iter().any(|t| t.contains("media_player")));

    let switch = &configs
      .iter()
      .find(|(t, _)| t.contains("/switch/"))
      .unwrap()
      .1;
    assert_eq!(
      switch["unique_id"],
      json!("rokudeck_X00400ABC_power_switch")
    );
    assert_eq!(
      switch["command_topic"],
      json!("rokudeck/X00400ABC/command/power")
    );
    assert_eq!(switch["state_topic"], json!("rokudeck/X00400ABC/state"));
    assert_eq!(switch["payload_on"], json!("on"));
    assert_eq!(switch["availability_mode"], json!("all"));
    assert_eq!(
      switch["availability"],
      json!([
        { "topic": "rokudeck/status" },
        { "topic": "rokudeck/X00400ABC/availability" }
      ])
    );
    assert_eq!(
      switch["device"],
      json!({
        "identifiers": ["rokudeck_X00400ABC"],
        "name": "TV da Sala",
        "model": "50U6125",
        "manufacturer": "Roku",
        "serial_number": "X00400ABC",
      })
    );
    assert_eq!(switch["origin"]["sw_version"], json!("0.3.0"));

    let home = &configs
      .iter()
      .find(|(t, _)| t.ends_with("/button/rokudeck_X00400ABC/home/config"))
      .unwrap()
      .1;
    assert_eq!(home["payload_press"], json!("Home"));
    assert_eq!(
      home["command_topic"],
      json!("rokudeck/X00400ABC/command/key")
    );
    // Toda tecla de botão passa na validação de comandos.
    for (key, ..) in HA_BUTTONS {
      assert!(crate::ecp::validate_key(key).is_ok(), "{key}");
    }
    // ids únicos
    let ids: HashSet<String> = configs
      .iter()
      .map(|(_, v)| v["unique_id"].as_str().unwrap().to_string())
      .collect();
    assert_eq!(ids.len(), configs.len());
  }

  #[test]
  fn options_use_lwt_credentials_and_tls() {
    let cfg = MqttSettings {
      enabled: true,
      host: " broker ".into(),
      username: "u".into(),
      password: "p".into(),
      tls: true,
      base_topic: "casa".into(),
      ..Default::default()
    };
    let o = options(&cfg, "rokudeck-x", true);
    assert_eq!(o.broker_address(), ("broker".to_string(), 1883));
    let will = o.last_will().unwrap();
    assert_eq!(will.topic, "casa/status");
    assert_eq!(&will.message[..], b"offline");
    assert!(will.retain);
    let login = o.credentials().unwrap();
    assert_eq!(
      (login.username.as_str(), login.password.as_str()),
      ("u", "p")
    );
    assert!(matches!(o.transport(), Transport::Tls(_)));
    let plain = options(&MqttSettings::default(), "x", false);
    assert!(plain.last_will().is_none() && plain.credentials().is_none());
  }

  #[test]
  fn connection_errors_are_friendly() {
    assert_eq!(
      connection_error(&ConnectionError::ConnectionRefused(
        ConnectReturnCode::BadUserNamePassword
      )),
      Msg::MqttAuthFailed
    );
    assert_eq!(
      connection_error(&ConnectionError::NetworkTimeout),
      Msg::MqttTimeout
    );
    assert!(matches!(
      connection_error(&ConnectionError::Io(std::io::Error::other("refused"))),
      Msg::MqttConnectFailed(_)
    ));
  }

  #[tokio::test]
  async fn test_connection_reports_unreachable_broker() {
    // Porta local fechada: falha rápido, sem rede externa.
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    let cfg = MqttSettings {
      enabled: true,
      host: "127.0.0.1".into(),
      port,
      ..Default::default()
    };
    assert!(test_connection(&cfg).await.is_err());
  }
}
