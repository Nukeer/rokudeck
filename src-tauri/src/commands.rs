//! Comandos Tauri expostos ao frontend.

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use tauri::{AppHandle, State};

use crate::discovery;
use crate::ecp::{self, ActiveTvChannel, AppInfo, DeviceStatus, EcpError, RokuDevice, TvChannel};
use crate::known::{KnownDevice, KnownDevices};
use crate::wol;

/// Cache de ícones: (ip, appId) -> data URL.
#[derive(Default)]
pub struct IconCache(pub Mutex<HashMap<(String, String), String>>);

pub const TRAY_ID: &str = "main-tray";

/// Atualiza `known_devices.json`; falhas de disco não devem quebrar o controle.
fn remember(app: &AppHandle, known: &KnownDevices, devices: &[RokuDevice]) {
  if let Err(e) = known.upsert(app, devices) {
    log::warn!("{e}");
  }
}

#[tauri::command]
pub async fn discover_devices(
  app: AppHandle,
  known: State<'_, KnownDevices>,
) -> Result<Vec<RokuDevice>, String> {
  let devices = discovery::discover().await;
  remember(&app, &known, &devices);
  Ok(devices)
}

#[tauri::command]
pub async fn get_status(
  handle: AppHandle,
  known: State<'_, KnownDevices>,
  ip: String,
) -> Result<DeviceStatus, String> {
  let ip = ecp::validate_ip(&ip)?;
  let (info, app, player) = tokio::join!(
    ecp::device_info(ip),
    ecp::active_app(ip),
    ecp::media_player(ip)
  );

  let errors = [
    info.as_ref().err(),
    app.as_ref().err(),
    player.as_ref().err(),
  ];
  if errors
    .iter()
    .all(|e| matches!(e, Some(EcpError::Unreachable)))
  {
    return Err(EcpError::Unreachable.to_string());
  }
  let limited = errors
    .iter()
    .any(|e| matches!(e, Some(EcpError::Forbidden)));
  if let Ok(d) = &info {
    remember(&handle, &known, std::slice::from_ref(d));
  }

  Ok(DeviceStatus {
    power_mode: info.ok().map(|d| d.power_mode).filter(|p| !p.is_empty()),
    active_app: app.ok().flatten(),
    player: player.ok().flatten(),
    limited,
  })
}

#[tauri::command]
pub async fn get_apps(ip: String) -> Result<Vec<AppInfo>, String> {
  let ip = ecp::validate_ip(&ip)?;
  Ok(ecp::apps(ip).await?)
}

#[tauri::command]
pub async fn get_app_icon(
  ip: String,
  app_id: String,
  cache: State<'_, IconCache>,
) -> Result<String, String> {
  let addr = ecp::validate_ip(&ip)?;
  ecp::validate_app_id(&app_id)?;
  let key = (addr.to_string(), app_id.clone());
  if let Some(url) = cache
    .0
    .lock()
    .map_err(|_| "Cache de ícones indisponível")?
    .get(&key)
  {
    return Ok(url.clone());
  }
  let (content_type, bytes) = ecp::app_icon(addr, &app_id).await?;
  let url = format!(
    "data:{content_type};base64,{}",
    base64::engine::general_purpose::STANDARD.encode(bytes)
  );
  if let Ok(mut map) = cache.0.lock() {
    map.insert(key, url.clone());
  }
  Ok(url)
}

#[tauri::command]
pub async fn send_key(ip: String, key: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  let key = ecp::validate_key(&key)?;
  Ok(ecp::keypress(ip, key).await?)
}

#[tauri::command]
pub async fn send_text(ip: String, text: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  if text.chars().count() > 500 {
    return Err("Texto muito longo (máximo de 500 caracteres)".into());
  }
  Ok(ecp::send_text(ip, &text).await?)
}

#[tauri::command]
pub async fn launch_app(ip: String, app_id: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  ecp::validate_app_id(&app_id)?;
  Ok(ecp::launch(ip, &app_id).await?)
}

#[tauri::command]
pub async fn search_browse(
  ip: String,
  keyword: String,
  provider_id: Option<String>,
  launch: bool,
) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  let keyword = ecp::validate_keyword(&keyword)?;
  if let Some(p) = &provider_id {
    ecp::validate_app_id(p)?;
  }
  Ok(ecp::search_browse(ip, keyword, provider_id.as_deref(), launch).await?)
}

#[tauri::command]
pub async fn launch_content(
  ip: String,
  app_id: String,
  content_id: String,
  media_type: Option<String>,
) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  ecp::validate_app_id(&app_id)?;
  ecp::validate_content_id(&content_id)?;
  let media_type = media_type
    .as_deref()
    .map(ecp::validate_media_type)
    .transpose()?;
  Ok(ecp::launch_content(ip, &app_id, &content_id, media_type).await?)
}

#[tauri::command]
pub async fn key_down(ip: String, key: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  let key = ecp::validate_key(&key)?;
  Ok(ecp::keydown(ip, key).await?)
}

#[tauri::command]
pub async fn key_up(ip: String, key: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  let key = ecp::validate_key(&key)?;
  Ok(ecp::keyup(ip, key).await?)
}

#[tauri::command]
pub async fn get_tv_channels(ip: String) -> Result<Vec<TvChannel>, String> {
  let ip = ecp::validate_ip(&ip)?;
  Ok(ecp::tv_channels(ip).await?)
}

#[tauri::command]
pub async fn get_active_tv_channel(ip: String) -> Result<Option<ActiveTvChannel>, String> {
  let ip = ecp::validate_ip(&ip)?;
  Ok(ecp::active_tv_channel(ip).await?)
}

#[tauri::command]
pub async fn launch_tv_channel(ip: String, channel: String) -> Result<(), String> {
  let ip = ecp::validate_ip(&ip)?;
  ecp::validate_channel(&channel)?;
  Ok(ecp::launch_tv_channel(ip, &channel).await?)
}

#[tauri::command]
pub fn get_known_devices(
  app: AppHandle,
  known: State<'_, KnownDevices>,
) -> Result<Vec<KnownDevice>, String> {
  known.list(&app)
}

/// Acorda a TV: magic packets para cada MAC conhecido e, em seguida, tenta
/// `PowerOn` via ECP (TVs em modo de espera com inicialização rápida).
#[tauri::command]
pub async fn wake_device(
  app: AppHandle,
  known: State<'_, KnownDevices>,
  serial: String,
) -> Result<(), String> {
  let device = known
    .get(&app, &serial)?
    .ok_or_else(|| format!("Dispositivo desconhecido: {serial}"))?;
  let macs: Vec<[u8; 6]> = device
    .macs
    .iter()
    .filter_map(|m| wol::parse_mac(m))
    .collect();
  if macs.is_empty() {
    return Err(format!(
      "Nenhum endereço MAC conhecido para \"{}\"; conecte-se à TV ligada ao menos uma vez.",
      device.name
    ));
  }
  let last_ip = ecp::validate_ip(&device.last_ip).ok();
  let locals = discovery::local_ipv4s();
  if wol::send_magic_packets(&macs, last_ip, &locals).await == 0 {
    return Err("Falha ao enviar o pacote Wake-on-LAN".into());
  }
  if let Some(ip) = last_ip {
    let _ = ecp::keypress(ip, "PowerOn").await;
  }
  Ok(())
}

#[tauri::command]
pub fn set_tray_tooltip(app: AppHandle, text: String) -> Result<(), String> {
  let tray = app
    .tray_by_id(TRAY_ID)
    .ok_or("Ícone da bandeja não encontrado")?;
  let text: String = text.chars().take(120).collect();
  tray
    .set_tooltip(Some(text))
    .map_err(|e| format!("Falha ao atualizar a dica da bandeja: {e}"))
}
