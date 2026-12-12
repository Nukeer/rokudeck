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
  "Home",
  "Rev",
  "Fwd",
  "Play",
  "Select",
  "Left",
  "Right",
  "Down",
  "Up",
  "Back",
  "InstantReplay",
  "Info",
  "Backspace",
  "Search",
  "Enter",
  "FindRemote",
  "VolumeDown",
  "VolumeMute",
  "VolumeUp",
  "PowerOff",
  "PowerOn",
  "Power",
  "ChannelUp",
  "ChannelDown",
  "InputTuner",
  "InputHDMI1",
  "InputHDMI2",
  "InputHDMI3",
  "InputHDMI4",
  "InputAV1",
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
  /// MACs (Wi-Fi/Ethernet) para Wake-on-LAN; não vai para o frontend.
  #[serde(skip)]
  pub macs: Vec<String>,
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TvChannel {
  pub number: String,
  pub name: String,
  /// Conteúdo de `<type>` (ex.: "air-digital").
  pub kind: String,
  /// `<user-hidden>true</user-hidden>`.
  pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTvChannel {
  pub number: String,
  pub name: String,
  pub program_title: Option<String>,
  pub program_description: Option<String>,
  pub program_rating: Option<String>,
  /// Qualidade do sinal em %, se informada.
  pub signal_quality: Option<u32>,
}

/// Tipos de mídia aceitos por `/launch/<app>?mediaType=` (deep linking).
pub const MEDIA_TYPES: &[&str] = &[
  "movie",
  "episode",
  "season",
  "series",
  "shortFormVideo",
  "tvSpecial",
  "live",
  "special",
];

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
  let chars_ok = id
    .chars()
    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
  if !id.is_empty() && id.len() <= 64 && chars_ok && !id.starts_with('.') && !id.contains("..") {
    Ok(())
  } else {
    Err(format!("Identificador de app inválido: {id}"))
  }
}

/// Canal da TV aberta: "7", "13", "7.1"... (só dígitos e pontos).
pub fn validate_channel(ch: &str) -> Result<(), String> {
  let ok = !ch.is_empty()
    && ch.len() <= 16
    && ch.chars().all(|c| c.is_ascii_digit() || c == '.')
    && !ch.starts_with('.')
    && !ch.ends_with('.')
    && !ch.contains("..");
  if ok {
    Ok(())
  } else {
    Err(format!("Canal inválido: {ch}"))
  }
}

pub fn validate_media_type(t: &str) -> Result<&'static str, String> {
  MEDIA_TYPES
    .iter()
    .find(|m| **m == t)
    .copied()
    .ok_or_else(|| format!("Tipo de mídia inválido: {t}"))
}

pub fn validate_content_id(id: &str) -> Result<(), String> {
  let n = id.chars().count();
  if n == 0 || n > 300 || id.chars().any(char::is_control) {
    Err("Identificador de conteúdo inválido (1 a 300 caracteres)".into())
  } else {
    Ok(())
  }
}

/// Termo de busca: 1 a 200 caracteres (após remover espaços nas pontas).
pub fn validate_keyword(kw: &str) -> Result<&str, String> {
  let kw = kw.trim();
  let n = kw.chars().count();
  if n == 0 || n > 200 || kw.chars().any(char::is_control) {
    Err("Termo de busca inválido (1 a 200 caracteres)".into())
  } else {
    Ok(kw)
  }
}

/// Codifica uma string inteira em percent-encoding (para query strings).
pub fn encode_component(s: &str) -> String {
  s.chars().map(encode_char).collect()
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
  let resp = client()
    .get(url(ip, path))
    .send()
    .await
    .map_err(map_send_err)?;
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

pub async fn keydown(ip: Ipv4Addr, key: &str) -> Result<(), EcpError> {
  post(ip, &format!("/keydown/{key}")).await
}

pub async fn keyup(ip: Ipv4Addr, key: &str) -> Result<(), EcpError> {
  post(ip, &format!("/keyup/{key}")).await
}

/// Monta o caminho de `/search/browse`. Entradas já validadas.
pub fn search_path(keyword: &str, provider_id: Option<&str>, launch: bool) -> String {
  let mut path = format!("/search/browse?keyword={}", encode_component(keyword));
  if let Some(p) = provider_id {
    path.push_str(&format!("&provider-id={}", encode_component(p)));
    if launch {
      path.push_str("&launch=true");
    }
  }
  path
}

pub async fn search_browse(
  ip: Ipv4Addr,
  keyword: &str,
  provider_id: Option<&str>,
  launch: bool,
) -> Result<(), EcpError> {
  post(ip, &search_path(keyword, provider_id, launch)).await
}

/// Monta o caminho de deep link `/launch/<app>?contentId=..&mediaType=..`. Entradas já validadas.
pub fn launch_content_path(app_id: &str, content_id: &str, media_type: Option<&str>) -> String {
  let mut path = format!(
    "/launch/{app_id}?contentId={}",
    encode_component(content_id)
  );
  if let Some(t) = media_type {
    path.push_str(&format!("&mediaType={}", encode_component(t)));
  }
  path
}

pub async fn launch_content(
  ip: Ipv4Addr,
  app_id: &str,
  content_id: &str,
  media_type: Option<&str>,
) -> Result<(), EcpError> {
  post(ip, &launch_content_path(app_id, content_id, media_type)).await
}

pub async fn launch_tv_channel(ip: Ipv4Addr, channel: &str) -> Result<(), EcpError> {
  post(
    ip,
    &format!("/launch/tvinput.dtv?ch={}", encode_component(channel)),
  )
  .await
}

/// Lista de canais da TV aberta. Vazia se o aparelho não for TV (404).
pub async fn tv_channels(ip: Ipv4Addr) -> Result<Vec<TvChannel>, EcpError> {
  match get_text(ip, "/query/tv-channels").await {
    Ok(xml) => parse_tv_channels(&xml),
    Err(EcpError::Status(404)) => Ok(Vec::new()),
    Err(e) => Err(e),
  }
}

/// Canal sintonizado. `None` fora do sintonizador, sem canal ou se não for TV (404).
pub async fn active_tv_channel(ip: Ipv4Addr) -> Result<Option<ActiveTvChannel>, EcpError> {
  match get_text(ip, "/query/tv-active-channel").await {
    Ok(xml) => parse_active_tv_channel(&xml),
    Err(EcpError::Status(404)) => Ok(None),
    Err(e) => Err(e),
  }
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
  roxmltree::Document::parse(xml.trim_start_matches('\u{feff}'))
    .map_err(|e| EcpError::Invalid(e.to_string()))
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
    .unwrap_or_else(|| {
      if model.is_empty() {
        format!("Roku ({ip})")
      } else {
        model.clone()
      }
    });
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
    macs: parse_macs(root),
  })
}

/// MACs de `<wifi-mac>` e `<ethernet-mac>`, normalizados, sem vazios/nulos.
fn parse_macs(root: roxmltree::Node) -> Vec<String> {
  let mut macs: Vec<String> = Vec::new();
  for tag in ["wifi-mac", "ethernet-mac"] {
    if let Some(m) = child_text(root, tag)
      .as_deref()
      .and_then(crate::wol::normalize_mac)
      && !macs.contains(&m)
    {
      macs.push(m);
    }
  }
  macs
}

/// Primeiro filho entre os nomes dados que tenha texto.
fn child_text_any(node: roxmltree::Node, names: &[&str]) -> Option<String> {
  names.iter().find_map(|n| child_text(node, n))
}

fn is_true(v: Option<String>) -> bool {
  v.is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

/// Resposta de `/query/tv-channels`: `<tv-channels><channel>...</channel>...</tv-channels>`.
pub fn parse_tv_channels(xml: &str) -> Result<Vec<TvChannel>, EcpError> {
  let doc = parse_doc(xml)?;
  Ok(
    doc
      .root_element()
      .children()
      .filter(|n| n.has_tag_name("channel"))
      .filter_map(|n| {
        let number = child_text(n, "number")?;
        Some(TvChannel {
          name: child_text(n, "name").unwrap_or_default(),
          kind: child_text(n, "type").unwrap_or_default(),
          hidden: is_true(child_text(n, "user-hidden")),
          number,
        })
      })
      .collect(),
  )
}

/// "87", "87%" ou "87.5" -> 87.
fn parse_percent(s: &str) -> Option<u32> {
  let t = s.trim().trim_end_matches('%').trim();
  t.parse::<u32>()
    .ok()
    .or_else(|| {
      t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u32)
    })
    .map(|v| v.min(100))
}

/// Resposta de `/query/tv-active-channel`: `<tv-channel><channel>...</channel></tv-channel>`.
/// Fora do sintonizador vem `<channel />` vazio -> `None`.
pub fn parse_active_tv_channel(xml: &str) -> Result<Option<ActiveTvChannel>, EcpError> {
  let doc = parse_doc(xml)?;
  let root = doc.root_element();
  let ch = if root.has_tag_name("channel") {
    Some(root)
  } else {
    root.children().find(|n| n.has_tag_name("channel"))
  };
  let Some(ch) = ch else { return Ok(None) };
  let Some(number) = child_text(ch, "number") else {
    return Ok(None);
  };
  Ok(Some(ActiveTvChannel {
    number,
    name: child_text(ch, "name").unwrap_or_default(),
    program_title: child_text(ch, "program-title"),
    program_description: child_text(ch, "program-description"),
    program_rating: child_text_any(ch, &["program-ratings", "program-rating"]),
    signal_quality: child_text_any(ch, &["signal-quality-percent", "signal-quality"])
      .as_deref()
      .and_then(parse_percent),
  }))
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
  t.parse::<u64>().ok().or_else(|| {
    t.parse::<f64>()
      .ok()
      .filter(|v| *v >= 0.0)
      .map(|v| v as u64)
  })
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
        n.text()
          .map(|t| t.trim().to_string())
          .filter(|t| !t.is_empty())
      } else {
        n.attributes()
          .find(|a| a.name().eq_ignore_ascii_case("title") || a.name().eq_ignore_ascii_case("name"))
          .map(|a| a.value().trim().to_string())
          .filter(|t| !t.is_empty())
      }
    });

  Ok(Some(PlayerInfo {
    state,
    position_ms,
    duration_ms,
    is_live,
    title,
  }))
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
      AppInfo {
        id: "12".into(),
        name: "Netflix".into(),
        kind: "appl".into(),
        version: "4.1.218".into()
      }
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
    let p = parse_media_player(r#"<player error="false" state="close"/>"#)
      .unwrap()
      .unwrap();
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

  // Respostas reais de uma Roku TV (AOC, sintonizador ISDB) sem canais escaneados
  // e rodando um app (fora do sintonizador).
  const REAL_TV_CHANNELS_EMPTY: &str =
    "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<tv-channels />\n";
  const REAL_ACTIVE_CHANNEL_EMPTY: &str =
    "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<tv-channel>\n\t<channel />\n</tv-channel>\n";

  // Formato documentado do ECP com canais escaneados (dados fictícios).
  const TV_CHANNELS: &str = r#"<?xml version="1.0" encoding="UTF-8" ?>
<tv-channels>
	<channel>
		<number>7.1</number>
		<name>Canal Sete HD</name>
		<type>air-digital</type>
		<user-hidden>false</user-hidden>
	</channel>
	<channel>
		<number>13.2</number>
		<name>Treze</name>
		<type>air-digital</type>
		<user-hidden>true</user-hidden>
	</channel>
	<channel>
		<name>Sem número</name>
	</channel>
</tv-channels>"#;

  const ACTIVE_CHANNEL: &str = r#"<?xml version="1.0" encoding="UTF-8" ?>
<tv-channel>
	<channel>
		<number>7.1</number>
		<name>Canal Sete HD</name>
		<type>air-digital</type>
		<user-hidden>false</user-hidden>
		<active-input>true</active-input>
		<signal-mode>1080i</signal-mode>
		<signal-quality>87</signal-quality>
		<signal-strength>-56</signal-strength>
		<program-title>Jornal da Noite</program-title>
		<program-description>Notícias &amp; esportes</program-description>
		<program-ratings>L</program-ratings>
		<program-has-cc>true</program-has-cc>
	</channel>
</tv-channel>"#;

  #[test]
  fn tv_channels_real_empty() {
    assert!(
      parse_tv_channels(REAL_TV_CHANNELS_EMPTY)
        .unwrap()
        .is_empty()
    );
    assert_eq!(
      parse_active_tv_channel(REAL_ACTIVE_CHANNEL_EMPTY).unwrap(),
      None
    );
  }

  #[test]
  fn tv_channels_list() {
    let list = parse_tv_channels(TV_CHANNELS).unwrap();
    assert_eq!(
      list,
      vec![
        TvChannel {
          number: "7.1".into(),
          name: "Canal Sete HD".into(),
          kind: "air-digital".into(),
          hidden: false
        },
        TvChannel {
          number: "13.2".into(),
          name: "Treze".into(),
          kind: "air-digital".into(),
          hidden: true
        },
      ]
    );
  }

  #[test]
  fn active_tv_channel_full() {
    let c = parse_active_tv_channel(ACTIVE_CHANNEL).unwrap().unwrap();
    assert_eq!(
      c,
      ActiveTvChannel {
        number: "7.1".into(),
        name: "Canal Sete HD".into(),
        program_title: Some("Jornal da Noite".into()),
        program_description: Some("Notícias & esportes".into()),
        program_rating: Some("L".into()),
        signal_quality: Some(87),
      }
    );
  }

  #[test]
  fn active_tv_channel_minimal_and_percent_variant() {
    let xml = "<tv-channel><channel><number>13</number><signal-quality-percent>100%</signal-quality-percent></channel></tv-channel>";
    let c = parse_active_tv_channel(xml).unwrap().unwrap();
    assert_eq!(c.number, "13");
    assert_eq!(c.name, "");
    assert_eq!(c.program_title, None);
    assert_eq!(c.signal_quality, Some(100));
    assert_eq!(parse_percent("abc"), None);
    assert_eq!(parse_percent("250"), Some(100));
  }

  #[test]
  fn device_info_macs() {
    let xml = "<device-info><serial-number>S1</serial-number><wifi-mac>84:C8:A0:00:11:22</wifi-mac>\
<ethernet-mac>00:00:00:00:00:00</ethernet-mac></device-info>";
    assert_eq!(
      parse_device_info("10.0.0.2", xml).unwrap().macs,
      vec!["84:c8:a0:00:11:22".to_string()]
    );
    let xml = "<device-info><wifi-mac></wifi-mac><ethernet-mac>a8-4a-63-00-11-22</ethernet-mac></device-info>";
    assert_eq!(
      parse_device_info("10.0.0.2", xml).unwrap().macs,
      vec!["a8:4a:63:00:11:22".to_string()]
    );
    assert!(
      parse_device_info("10.0.0.2", DEVICE_INFO)
        .unwrap()
        .macs
        .is_empty()
    );
  }

  #[test]
  fn channel_validation() {
    for ok in ["7", "13", "7.1", "13.12", "2.1.3"] {
      assert!(validate_channel(ok).is_ok(), "{ok}");
    }
    for bad in [
      "",
      ".",
      "7.",
      ".7",
      "7..1",
      "7a",
      "7/1",
      "7 1",
      "7&x=1",
      "12345678901234567",
    ] {
      assert!(validate_channel(bad).is_err(), "{bad}");
    }
  }

  #[test]
  fn media_type_validation() {
    for t in MEDIA_TYPES {
      assert_eq!(validate_media_type(t), Ok(*t));
    }
    assert!(validate_media_type("Movie").is_err());
    assert!(validate_media_type("movie&x=1").is_err());
    assert!(validate_media_type("").is_err());
  }

  #[test]
  fn content_id_and_keyword_validation() {
    assert!(validate_content_id("abc-123").is_ok());
    assert!(validate_content_id(&"x".repeat(300)).is_ok());
    assert!(validate_content_id(&"x".repeat(301)).is_err());
    assert!(validate_content_id("").is_err());
    assert!(validate_content_id("a\nb").is_err());
    assert_eq!(
      validate_keyword("  Stranger Things "),
      Ok("Stranger Things")
    );
    assert!(validate_keyword("   ").is_err());
    assert!(validate_keyword(&"é".repeat(200)).is_ok());
    assert!(validate_keyword(&"é".repeat(201)).is_err());
  }

  #[test]
  fn query_paths_are_encoded() {
    assert_eq!(
      search_path("a b&c", None, true),
      "/search/browse?keyword=a%20b%26c"
    );
    assert_eq!(
      search_path("Coração", Some("12"), true),
      "/search/browse?keyword=Cora%C3%A7%C3%A3o&provider-id=12&launch=true"
    );
    assert_eq!(
      search_path("x", Some("12"), false),
      "/search/browse?keyword=x&provider-id=12"
    );
    assert_eq!(
      launch_content_path("12", "81/x?y=1&z", Some("movie")),
      "/launch/12?contentId=81%2Fx%3Fy%3D1%26z&mediaType=movie"
    );
    assert_eq!(
      launch_content_path("837", "dQw4w9WgXcQ", None),
      "/launch/837?contentId=dQw4w9WgXcQ"
    );
  }
}
