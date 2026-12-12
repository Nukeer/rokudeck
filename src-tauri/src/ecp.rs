//! Cliente do External Control Protocol (ECP) do Roku: HTTP na porta 8060.

use std::net::Ipv4Addr;
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;

pub const ECP_PORT: u16 = 8060;

/// Mensagem exibida quando a TV recusa comandos (HTTP 403).
pub const LIMITED_MSG: &str = "A TV recusou o comando (controle por apps limitado). No Roku, abra \
Configurações > Sistema > Configurações avançadas > Controle por apps móveis e escolha \"Permissivo\".";

/// Conjunto de teclas aceitas pelo ECP.
pub const VALID_KEYS: &[&str] = &[
  "Home", "Rev", "Fwd", "Play", "Select", "Left", "Right", "Down", "Up", "Back",
  "InstantReplay", "Info", "Backspace", "Search", "Enter", "FindRemote", "VolumeDown",
  "VolumeMute", "VolumeUp", "PowerOff", "PowerOn", "Power", "ChannelUp", "ChannelDown",
  "InputTuner", "InputHDMI1", "InputHDMI2", "InputHDMI3", "InputHDMI4", "InputAV1",
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RokuDevice {
  pub ip: String,
  pub serial: String,
  pub name: String,
  pub model: String,
  pub is_tv: bool,
  pub power_mode: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
  pub id: String,
  pub name: String,
  pub kind: String,
  pub version: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
  pub state: String,
  pub position_ms: Option<u64>,
  pub duration_ms: Option<u64>,
  pub is_live: bool,
  pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatus {
  pub active_app: Option<AppInfo>,
  pub player: Option<PlayerInfo>,
  pub power_mode: Option<String>,
  pub limited: bool,
}

/// Erros internos do ECP; convertidos em texto PT-BR para o frontend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EcpError {
  /// HTTP 403: "Controle por apps móveis" está limitado/desativado.
  Forbidden,
  /// Não foi possível conectar / tempo esgotado.
  Unreachable,
  /// Outro status HTTP inesperado.
  Status(u16),
  /// Resposta inválida (XML malformado etc.).
  Invalid(String),
}

impl std::fmt::Display for EcpError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      EcpError::Forbidden => f.write_str(LIMITED_MSG),
      EcpError::Unreachable => f.write_str("TV não respondeu"),
      EcpError::Status(s) => write!(f, "A TV respondeu com erro HTTP {s}"),
      EcpError::Invalid(m) => write!(f, "Resposta inválida da TV: {m}"),
    }
  }
}

impl From<EcpError> for String {
  fn from(e: EcpError) -> String {
    e.to_string()
  }
}

/// Cliente HTTP compartilhado (timeout curto: tudo é rede local).
pub fn client() -> &'static reqwest::Client {
  static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
  CLIENT.get_or_init(|| {
    reqwest::Client::builder()
      .timeout(Duration::from_secs(2))
      .connect_timeout(Duration::from_millis(1500))
      .no_proxy()
      .build()
      .expect("falha ao criar cliente HTTP")
  })
}

// ---------------------------------------------------------------------------
// Validação de entradas vindas do frontend
// ---------------------------------------------------------------------------

pub fn validate_ip(ip: &str) -> Result<Ipv4Addr, String> {
  ip.trim()
    .parse::<Ipv4Addr>()
    .map_err(|_| format!("Endereço IP inválido: {ip}"))
}

pub fn validate_key(key: &str) -> Result<&'static str, String> {
  VALID_KEYS
    .iter()
    .find(|k| **k == key)
    .copied()
    .ok_or_else(|| format!("Tecla desconhecida: {key}"))
}

pub fn validate_app_id(id: &str) -> Result<(), String> {
  // Aceita '.' porque entradas de TV usam ids como "tvinput.hdmi1"; sem '/', e
  // sem ".." nem ponto inicial, não há como escapar do caminho.
  let chars_ok = id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
  if !id.is_empty() && id.len() <= 64 && chars_ok && !id.starts_with('.') && !id.contains("..") {
    Ok(())
  } else {
    Err(format!("Identificador de app inválido: {id}"))
  }
}

/// Codifica um caractere (UTF-8) em percent-encoding para `Lit_`.
pub fn encode_char(c: char) -> String {
  let mut buf = [0u8; 4];
  let mut out = String::new();
  for b in c.encode_utf8(&mut buf).bytes() {
    if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
      out.push(b as char);
    } else {
      out.push_str(&format!("%{b:02X}"));
    }
  }
  out
}

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

fn url(ip: Ipv4Addr, path: &str) -> String {
  format!("http://{ip}:{ECP_PORT}{path}")
}

fn map_send_err(_e: reqwest::Error) -> EcpError {
  EcpError::Unreachable
}

fn check_status(resp: &reqwest::Response) -> Result<(), EcpError> {
  let s = resp.status();
  if s == reqwest::StatusCode::FORBIDDEN {
    Err(EcpError::Forbidden)
  } else if !s.is_success() {
    Err(EcpError::Status(s.as_u16()))
  } else {
    Ok(())
  }
}

async fn get_text(ip: Ipv4Addr, path: &str) -> Result<String, EcpError> {
  let resp = client().get(url(ip, path)).send().await.map_err(map_send_err)?;
  check_status(&resp)?;
  resp.text().await.map_err(map_send_err)
}

async fn post(ip: Ipv4Addr, path: &str) -> Result<(), EcpError> {
  let resp = client()
    .post(url(ip, path))
    .header(reqwest::header::CONTENT_LENGTH, "0")
    .send()
    .await
    .map_err(map_send_err)?;
  check_status(&resp)
}

pub async fn device_info(ip: Ipv4Addr) -> Result<RokuDevice, EcpError> {
  let xml = get_text(ip, "/query/device-info").await?;
  parse_device_info(&ip.to_string(), &xml)
}

pub async fn active_app(ip: Ipv4Addr) -> Result<Option<AppInfo>, EcpError> {
  let xml = get_text(ip, "/query/active-app").await?;
  parse_active_app(&xml)
}

pub async fn media_player(ip: Ipv4Addr) -> Result<Option<PlayerInfo>, EcpError> {
  let xml = get_text(ip, "/query/media-player").await?;
  parse_media_player(&xml)
}

pub async fn apps(ip: Ipv4Addr) -> Result<Vec<AppInfo>, EcpError> {
  let xml = get_text(ip, "/query/apps").await?;
  parse_apps(&xml)
}

/// Retorna (content-type, bytes) do ícone do app.
pub async fn app_icon(ip: Ipv4Addr, app_id: &str) -> Result<(String, Vec<u8>), EcpError> {
  let resp = client()
    .get(url(ip, &format!("/query/icon/{app_id}")))
    .send()
    .await
    .map_err(map_send_err)?;
  check_status(&resp)?;
  let ct = resp
    .headers()
    .get(reqwest::header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .map(|s| s.split(';').next().unwrap_or(s).trim().to_string())
    .filter(|s| s.starts_with("image/"))
    .unwrap_or_else(|| "image/png".to_string());
  let bytes = resp.bytes().await.map_err(map_send_err)?;
  if bytes.is_empty() {
    return Err(EcpError::Invalid("ícone vazio".into()));
  }
  Ok((ct, bytes.to_vec()))
}

pub async fn keypress(ip: Ipv4Addr, key: &str) -> Result<(), EcpError> {
  post(ip, &format!("/keypress/{key}")).await
}

pub async fn launch(ip: Ipv4Addr, app_id: &str) -> Result<(), EcpError> {
  post(ip, &format!("/launch/{app_id}")).await
}

pub async fn send_text(ip: Ipv4Addr, text: &str) -> Result<(), EcpError> {
  for c in text.chars() {
    post(ip, &format!("/keypress/Lit_{}", encode_char(c))).await?;
  }
  Ok(())
}

// ---------------------------------------------------------------------------
// Parsing de XML
// ---------------------------------------------------------------------------

fn parse_doc(xml: &str) -> Result<roxmltree::Document<'_>, EcpError> {
  roxmltree::Document::parse(xml.trim_start_matches('\u{feff}')).map_err(|e| EcpError::Invalid(e.to_string()))
}

fn child_text(node: roxmltree::Node, name: &str) -> Option<String> {
  node
    .children()
    .find(|n| n.has_tag_name(name))
    .and_then(|n| n.text())
    .map(|t| t.trim().to_string())
    .filter(|t| !t.is_empty())
}

pub fn parse_device_info(ip: &str, xml: &str) -> Result<RokuDevice, EcpError> {
  let doc = parse_doc(xml)?;
  let root = doc.root_element();
  let model = child_text(root, "model-name").unwrap_or_default();
  let name = child_text(root, "user-device-name")
    .or_else(|| child_text(root, "friendly-device-name"))
    .or_else(|| child_text(root, "friendly-model-name"))
    .unwrap_or_else(|| if model.is_empty() { format!("Roku ({ip})") } else { model.clone() });
  let serial = child_text(root, "serial-number")
    .or_else(|| child_text(root, "device-id"))
    .unwrap_or_else(|| ip.to_string());
  Ok(RokuDevice {
    ip: ip.to_string(),
    serial,
    name,
    model,
    is_tv: child_text(root, "is-tv").is_some_and(|v| v.eq_ignore_ascii_case("true")),
    power_mode: child_text(root, "power-mode").unwrap_or_default(),
  })
}

fn app_from_node(n: roxmltree::Node) -> AppInfo {
  AppInfo {
    id: n.attribute("id").unwrap_or_default().trim().to_string(),
    name: n.text().unwrap_or_default().trim().to_string(),
    kind: n.attribute("type").unwrap_or_default().to_string(),
    version: n.attribute("version").unwrap_or_default().to_string(),
  }
}

pub fn parse_active_app(xml: &str) -> Result<Option<AppInfo>, EcpError> {
  let doc = parse_doc(xml)?;
  let root = doc.root_element();
  let Some(app) = root.children().find(|n| n.has_tag_name("app")) else {
    return Ok(None);
  };
  let info = app_from_node(app);
  if info.id.is_empty() {
    // Tela inicial: <app>Roku</app> sem id.
    return Ok(Some(AppInfo {
      id: String::new(),
      name: "Início".to_string(),
      kind: "menu".to_string(),
      version: String::new(),
    }));
  }
  Ok(Some(info))
}

pub fn parse_apps(xml: &str) -> Result<Vec<AppInfo>, EcpError> {
  let doc = parse_doc(xml)?;
  Ok(
    doc
      .root_element()
      .children()
      .filter(|n| n.has_tag_name("app"))
      .map(app_from_node)
      .filter(|a| !a.id.is_empty())
      .collect(),
  )
}

/// Converte "1234 ms" (ou "1234") em u64.
fn parse_ms(s: &str) -> Option<u64> {
  let t = s.trim();
  let t = t.strip_suffix("ms").unwrap_or(t).trim();
  t.parse::<u64>().ok().or_else(|| t.parse::<f64>().ok().filter(|v| *v >= 0.0).map(|v| v as u64))
}

pub fn parse_media_player(xml: &str) -> Result<Option<PlayerInfo>, EcpError> {
  let doc = parse_doc(xml)?;
  let root = doc.root_element();
  if !root.has_tag_name("player") {
    return Ok(None);
  }
  let state = root.attribute("state").unwrap_or_default().to_string();
  let position_ms = child_text(root, "position").as_deref().and_then(parse_ms);
  let duration_ms = child_text(root, "duration").as_deref().and_then(parse_ms);
  let is_live = child_text(root, "is_live")
    .or_else(|| child_text(root, "is-live"))
    .is_some_and(|v| v.eq_ignore_ascii_case("true"));

  // O ECP normalmente não expõe o título. Procuramos qualquer elemento <title>
  // ou atributo title/name fora de <plugin> (cujo name é o nome do app).
  let title = root
    .descendants()
    .filter(|n| n.is_element() && !n.has_tag_name("plugin") && *n != root)
    .find_map(|n| {
      if n.tag_name().name().eq_ignore_ascii_case("title") {
        n.text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
      } else {
        n.attributes()
          .find(|a| a.name().eq_ignore_ascii_case("title") || a.name().eq_ignore_ascii_case("name"))
          .map(|a| a.value().trim().to_string())
          .filter(|t| !t.is_empty())
      }
    });

  Ok(Some(PlayerInfo { state, position_ms, duration_ms, is_live, title }))
}

#[cfg(test)]
mod tests {
  use super::*;

  const DEVICE_INFO: &str = r#"<?xml version="1.0" encoding="UTF-8" ?>
<device-info>
  <udn>28001240-0000-1000-8000-d8313456789a</udn>
  <serial-number>X01900ABCDEF</serial-number>
  <device-id>S0012345678</device-id>
  <vendor-name>TCL</vendor-name>
  <model-name>6 Series 4K TV</model-name>
  <model-number>7105X</model-number>
  <friendly-device-name>TCL Roku TV</friendly-device-name>
  <user-device-name>TV da Sala</user-device-name>
  <is-tv>true</is-tv>
  <power-mode>PowerOn</power-mode>
</device-info>"#;

  #[test]
  fn device_info_full() {
    let d = parse_device_info("192.168.0.10", DEVICE_INFO).unwrap();
    assert_eq!(d.serial, "X01900ABCDEF");
    assert_eq!(d.name, "TV da Sala");
    assert_eq!(d.model, "6 Series 4K TV");
    assert!(d.is_tv);
    assert_eq!(d.power_mode, "PowerOn");
  }

  #[test]
  fn device_info_fallbacks() {
    let xml = "<device-info><serial-number>ABC</serial-number><model-name>Roku Express</model-name><is-tv>false</is-tv></device-info>";
    let d = parse_device_info("10.0.0.5", xml).unwrap();
    assert_eq!(d.name, "Roku Express");
    assert!(!d.is_tv);
    assert_eq!(d.power_mode, "");
  }

  #[test]
  fn active_app_home() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8" ?><active-app><app>Roku</app></active-app>"#;
    let a = parse_active_app(xml).unwrap().unwrap();
    assert_eq!(a.id, "");
    assert_eq!(a.name, "Início");
    assert_eq!(a.kind, "menu");
  }

  #[test]
  fn active_app_netflix_with_screensaver() {
    let xml = r#"<active-app>
  <app id="12" type="appl" version="4.1.218">Netflix</app>
  <screensaver id="55545" type="ssvr" version="2.0.1">Default screensaver</screensaver>
</active-app>"#;
    let a = parse_active_app(xml).unwrap().unwrap();
    assert_eq!(
      a,
      AppInfo { id: "12".into(), name: "Netflix".into(), kind: "appl".into(), version: "4.1.218".into() }
    );
  }

  #[test]
  fn media_player_playing() {
    let xml = r#"<player error="false" state="play">
  <plugin bandwidth="25000000 bps" id="837" name="YouTube"/>
  <format audio="aac" captions="none" drm="none" video="vp9"/>
  <buffering current="1000" max="1000" target="0"/>
  <new_stream speed="128000 bps"/>
  <position>123456 ms</position>
  <duration>3600000 ms</duration>
  <is_live>false</is_live>
  <runtime>3600000 ms</runtime>
  <stream_segment bitrate="0" media_sequence="1" segment_type="mux" time="0"/>
</player>"#;
    let p = parse_media_player(xml).unwrap().unwrap();
    assert_eq!(p.state, "play");
    assert_eq!(p.position_ms, Some(123456));
    assert_eq!(p.duration_ms, Some(3600000));
    assert!(!p.is_live);
    assert_eq!(p.title, None, "plugin name não deve virar título");
  }

  #[test]
  fn media_player_idle_and_title() {
    let p = parse_media_player(r#"<player error="false" state="close"/>"#).unwrap().unwrap();
    assert_eq!(p.state, "close");
    assert_eq!(p.position_ms, None);

    let xml = r#"<player state="pause"><plugin id="1" name="App"/><content title="Meu Filme"/><is_live>true</is_live></player>"#;
    let p = parse_media_player(xml).unwrap().unwrap();
    assert_eq!(p.title.as_deref(), Some("Meu Filme"));
    assert!(p.is_live);
  }

  #[test]
  fn apps_list() {
    let xml = r#"<apps>
  <app id="tvinput.hdmi1" type="tvin" version="1.0.0">HDMI 1</app>
  <app id="12" type="appl" version="4.1.218">Netflix</app>
</apps>"#;
    let apps = parse_apps(xml).unwrap();
    assert_eq!(apps.len(), 2);
    assert_eq!(apps[1].name, "Netflix");
  }

  #[test]
  fn validation_and_encoding() {
    assert!(validate_ip("192.168.1.2").is_ok());
    assert!(validate_ip("evil.com/x").is_err());
    assert!(validate_key("VolumeUp").is_ok());
    assert!(validate_key("../launch").is_err());
    assert!(validate_app_id("12").is_ok());
    assert!(validate_app_id("12/../x").is_err());
    assert!(validate_app_id("tvinput.hdmi1").is_ok());
    assert!(validate_app_id("..").is_err());
    assert_eq!(encode_char('a'), "a");
    assert_eq!(encode_char(' '), "%20");
    assert_eq!(encode_char('é'), "%C3%A9");
  }
}
