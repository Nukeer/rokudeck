//! Camada de dispositivos usada pela API local e pelo MQTT: lista as TVs
//! conhecidas, lê o estado e executa comandos já validados.
//!
//! [`DeviceControl`] é um trait para os testes usarem um dispositivo falso
//! (nada de rede); [`AppControl`] é a implementação real, sobre o ECP, os
//! dispositivos conhecidos, o Wake-on-LAN e as macros.

use std::future::Future;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::ecp::{self, DeviceStatus};
use crate::i18n::Msg;
use crate::known::{KnownDevice, KnownDevices};

/// Tempo máximo para conferir se uma TV responde (lista de dispositivos).
const PROBE_TIMEOUT: Duration = Duration::from_millis(1500);
/// Tamanho máximo de um valor de comando (tecla, id de app/macro).
pub const MAX_COMMAND_LEN: usize = 128;

/// Dispositivo como a API o expõe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiDevice {
  pub serial: String,
  /// Nome dado pelo usuário (apelido) ou o nome da TV.
  pub display_name: String,
  pub name: String,
  pub model: String,
  pub is_tv: bool,
  pub ip: String,
  pub online: bool,
}

/// Ligada / desligada (standby, tela apagada ou sem resposta).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Power {
  On,
  Off,
}

/// Estado de uma TV (rota `status` da API e tópico `state` do MQTT).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TvState {
  pub serial: String,
  /// Respondeu ao ECP.
  pub online: bool,
  pub power: Power,
  /// `power-mode` bruto do ECP ("PowerOn", "DisplayOff"...).
  pub power_mode: Option<String>,
  /// Nome do app em primeiro plano.
  pub app: Option<String>,
  pub app_id: Option<String>,
  pub playing: bool,
  /// "play" | "pause" | "buffer" | "stop" | "close"...
  pub player_state: Option<String>,
  pub position_ms: Option<u64>,
  pub duration_ms: Option<u64>,
  /// "Controle por apps móveis" limitado na TV: parte do estado falta.
  pub limited: bool,
}

impl TvState {
  /// TV sem resposta: tratada como desligada.
  pub fn offline(serial: &str) -> Self {
    Self {
      serial: serial.to_string(),
      online: false,
      power: Power::Off,
      power_mode: None,
      app: None,
      app_id: None,
      playing: false,
      player_state: None,
      position_ms: None,
      duration_ms: None,
      limited: false,
    }
  }

  /// A partir do estado lido pelo ECP (mesmo código do `get_status`).
  pub fn from_status(serial: &str, s: &DeviceStatus) -> Self {
    // Respondeu mas sem power-mode (modo limitado): está ligada.
    let power = match s.power_mode.as_deref() {
      Some("PowerOn") | None => Power::On,
      Some(_) => Power::Off,
    };
    let player_state = s.player.as_ref().map(|p| p.state.clone());
    Self {
      serial: serial.to_string(),
      online: true,
      power,
      power_mode: s.power_mode.clone(),
      app: s.active_app.as_ref().map(|a| a.name.clone()),
      app_id: s
        .active_app
        .as_ref()
        .map(|a| a.id.clone())
        .filter(|id| !id.is_empty()),
      playing: player_state.as_deref() == Some("play"),
      player_state,
      position_ms: s.player.as_ref().and_then(|p| p.position_ms),
      duration_ms: s.player.as_ref().and_then(|p| p.duration_ms),
      limited: s.limited,
    }
  }
}

/// Comando já validado (mesmas regras para a API e o MQTT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
  /// Tecla da lista do ECP ([`ecp::VALID_KEYS`]).
  Key(&'static str),
  Launch(String),
  Power(bool),
  Macro(String),
}

impl Command {
  /// `kind` = "key" | "launch" | "power" | "macro"; `value` = tecla, id do
  /// app, "on"/"off" ou id da macro.
  pub fn parse(kind: &str, value: &str) -> Result<Command, Msg> {
    let value = value.trim();
    if value.len() > MAX_COMMAND_LEN {
      return Err(Msg::MqttInvalidCommand(kind.to_string()));
    }
    match kind {
      "key" | "keypress" => ecp::validate_key(value).map(Command::Key),
      "launch" => ecp::validate_app_id(value).map(|_| Command::Launch(value.to_string())),
      "power" => parse_power(value).map(Command::Power),
      "macro" => {
        if crate::macros::valid_id(value) {
          Ok(Command::Macro(value.to_string()))
        } else {
          Err(Msg::MacroInvalidId(value.to_string()))
        }
      }
      other => Err(Msg::MqttInvalidCommand(other.chars().take(32).collect())),
    }
  }
}

/// "on"/"off" (qualquer caixa; o Home Assistant manda "ON"/"OFF").
pub fn parse_power(value: &str) -> Result<bool, Msg> {
  match value.trim().to_ascii_lowercase().as_str() {
    "on" => Ok(true),
    "off" => Ok(false),
    _ => Err(Msg::MqttInvalidCommand(format!(
      "power {}",
      value.chars().take(16).collect::<String>()
    ))),
  }
}

/// Serial aceito nas rotas/tópicos: 1 a 64 caracteres `[A-Za-z0-9_-]`.
pub fn valid_serial(serial: &str) -> bool {
  (1..=64).contains(&serial.len())
    && serial
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Acesso aos dispositivos. Erros como [`Msg`] (`UnknownDevice` para serial
/// desconhecido, `TvUnreachable`...).
pub trait DeviceControl: Send + Sync + 'static {
  fn devices(&self) -> impl Future<Output = Result<Vec<ApiDevice>, Msg>> + Send;
  fn state(&self, serial: &str) -> impl Future<Output = Result<TvState, Msg>> + Send;
  fn keypress(
    &self,
    serial: &str,
    key: &'static str,
  ) -> impl Future<Output = Result<(), Msg>> + Send;
  fn launch(&self, serial: &str, app_id: &str) -> impl Future<Output = Result<(), Msg>> + Send;
  fn power(&self, serial: &str, on: bool) -> impl Future<Output = Result<(), Msg>> + Send;
  fn run_macro(&self, serial: &str, macro_id: &str)
  -> impl Future<Output = Result<(), Msg>> + Send;
}

/// Executa um comando validado.
pub async fn execute<C: DeviceControl>(c: &C, serial: &str, cmd: &Command) -> Result<(), Msg> {
  match cmd {
    Command::Key(k) => c.keypress(serial, k).await,
    Command::Launch(id) => c.launch(serial, id).await,
    Command::Power(on) => c.power(serial, *on).await,
    Command::Macro(id) => c.run_macro(serial, id).await,
  }
}

/// Nome exibido: o apelido (Configurações › Dispositivos) ou o nome da própria TV.
pub fn display_name(app: &AppHandle, d: &KnownDevice) -> String {
  crate::devices::display_name(app, &d.serial, &d.name)
}

/// Implementação real (ECP + dispositivos conhecidos + WoL + macros).
#[derive(Clone)]
pub struct AppControl {
  pub app: AppHandle,
}

impl AppControl {
  pub fn known(&self) -> Result<Vec<KnownDevice>, Msg> {
    self.app.state::<KnownDevices>().list(&self.app)
  }

  fn device(&self, serial: &str) -> Result<KnownDevice, Msg> {
    if !valid_serial(serial) {
      return Err(Msg::UnknownDevice(serial.chars().take(64).collect()));
    }
    self
      .app
      .state::<KnownDevices>()
      .get(&self.app, serial)?
      .ok_or_else(|| Msg::UnknownDevice(serial.to_string()))
  }

  fn ip(&self, serial: &str) -> Result<std::net::Ipv4Addr, Msg> {
    ecp::validate_ip(&self.device(serial)?.last_ip)
  }
}

impl DeviceControl for AppControl {
  async fn devices(&self) -> Result<Vec<ApiDevice>, Msg> {
    let list = self.known()?;
    let probes = list.iter().map(|d| async move {
      let Ok(ip) = ecp::validate_ip(&d.last_ip) else {
        return false;
      };
      matches!(
        tokio::time::timeout(PROBE_TIMEOUT, ecp::device_info(ip)).await,
        Ok(Ok(_))
      )
    });
    let online = futures::future::join_all(probes).await;
    Ok(
      list
        .iter()
        .zip(online)
        .map(|(d, online)| ApiDevice {
          serial: d.serial.clone(),
          display_name: display_name(&self.app, d),
          name: d.name.clone(),
          model: d.model.clone(),
          is_tv: d.is_tv,
          ip: d.last_ip.clone(),
          online,
        })
        .collect(),
    )
  }

  async fn state(&self, serial: &str) -> Result<TvState, Msg> {
    let ip = self.ip(serial)?;
    match crate::commands::fetch_status(ip).await {
      Ok((status, info)) => {
        if let Some(d) = &info {
          crate::commands::remember(
            &self.app,
            &self.app.state::<KnownDevices>(),
            std::slice::from_ref(d),
          );
        }
        Ok(TvState::from_status(serial, &status))
      }
      Err(Msg::TvUnreachable) => Ok(TvState::offline(serial)),
      Err(e) => Err(e),
    }
  }

  async fn keypress(&self, serial: &str, key: &'static str) -> Result<(), Msg> {
    let ip = self.ip(serial)?;
    ecp::keypress(ip, key).await.map_err(Msg::from)
  }

  async fn launch(&self, serial: &str, app_id: &str) -> Result<(), Msg> {
    let ip = self.ip(serial)?;
    ecp::launch(ip, app_id).await.map_err(Msg::from)
  }

  async fn power(&self, serial: &str, on: bool) -> Result<(), Msg> {
    let device = self.device(serial)?;
    if !on {
      let ip = ecp::validate_ip(&device.last_ip)?;
      return ecp::keypress(ip, "PowerOff").await.map_err(Msg::from);
    }
    // Mesmo caminho do botão "Ligar": WoL e depois PowerOn via ECP.
    match crate::commands::send_wake_packets(&device).await {
      Ok(Some(ip)) => {
        let _ = ecp::keypress(ip, "PowerOn").await;
        Ok(())
      }
      Ok(None) => Ok(()),
      // Sem MAC conhecido: só o PowerOn (TVs em espera com início rápido).
      Err(wol_err) => {
        let ip = ecp::validate_ip(&device.last_ip).map_err(|_| wol_err.clone())?;
        ecp::keypress(ip, "PowerOn").await.map_err(|_| wol_err)
      }
    }
  }

  async fn run_macro(&self, serial: &str, macro_id: &str) -> Result<(), Msg> {
    self.device(serial)?;
    crate::macros::spawn_macro(&self.app, macro_id, serial, crate::macros::MacroOrigin::Api)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ecp::{AppInfo, PlayerInfo};

  #[test]
  fn command_parsing_reuses_validation() {
    assert_eq!(Command::parse("key", "Home"), Ok(Command::Key("Home")));
    assert_eq!(
      Command::parse("keypress", " VolumeUp "),
      Ok(Command::Key("VolumeUp"))
    );
    assert!(matches!(
      Command::parse("key", "Rm -rf"),
      Err(Msg::UnknownKey(_))
    ));
    assert!(matches!(
      Command::parse("key", "home"),
      Err(Msg::UnknownKey(_))
    ));
    assert_eq!(
      Command::parse("launch", "12"),
      Ok(Command::Launch("12".into()))
    );
    assert!(matches!(
      Command::parse("launch", "../x"),
      Err(Msg::InvalidAppId(_))
    ));
    assert_eq!(Command::parse("power", "ON"), Ok(Command::Power(true)));
    assert_eq!(Command::parse("power", "off"), Ok(Command::Power(false)));
    assert!(Command::parse("power", "toggle").is_err());
    assert_eq!(
      Command::parse("macro", "m1"),
      Ok(Command::Macro("m1".into()))
    );
    assert!(matches!(
      Command::parse("macro", "bad id!"),
      Err(Msg::MacroInvalidId(_))
    ));
    assert!(matches!(
      Command::parse("reboot", "now"),
      Err(Msg::MqttInvalidCommand(_))
    ));
    assert!(Command::parse("launch", &"1".repeat(200)).is_err());
  }

  #[test]
  fn serial_validation() {
    assert!(valid_serial("X00400ABCDEF"));
    assert!(valid_serial("a-b_c"));
    assert!(!valid_serial(""));
    assert!(!valid_serial("../etc"));
    assert!(!valid_serial("a b"));
    assert!(!valid_serial(&"a".repeat(65)));
  }

  #[test]
  fn tv_state_from_status() {
    let s = DeviceStatus {
      active_app: Some(AppInfo {
        id: "12".into(),
        name: "Netflix".into(),
        kind: "appl".into(),
        version: "1".into(),
      }),
      player: Some(PlayerInfo {
        state: "play".into(),
        position_ms: Some(1000),
        duration_ms: Some(5000),
        is_live: false,
        title: None,
      }),
      power_mode: Some("PowerOn".into()),
      limited: false,
    };
    let st = TvState::from_status("S1", &s);
    assert!(st.online && st.playing);
    assert_eq!(st.power, Power::On);
    assert_eq!(st.app.as_deref(), Some("Netflix"));
    assert_eq!(st.app_id.as_deref(), Some("12"));
    assert_eq!(st.position_ms, Some(1000));

    let standby = DeviceStatus {
      active_app: None,
      player: None,
      power_mode: Some("DisplayOff".into()),
      limited: false,
    };
    let st = TvState::from_status("S1", &standby);
    assert_eq!(st.power, Power::Off);
    assert!(st.online && !st.playing);

    let off = TvState::offline("S1");
    assert!(!off.online);
    assert_eq!(off.power, Power::Off);
    let v = serde_json::to_value(&off).unwrap();
    assert_eq!(v["power"], serde_json::json!("off"));
    assert!(v.get("positionMs").is_some() && v.get("appId").is_some());
  }
}
