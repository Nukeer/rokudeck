//! Comandos Tauri expostos ao frontend.

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use tauri::{AppHandle, State};

use crate::discovery;
use crate::ecp::{self, AppInfo, DeviceStatus, EcpError, RokuDevice};

/// Cache de ícones: (ip, appId) -> data URL.
#[derive(Default)]
pub struct IconCache(pub Mutex<HashMap<(String, String), String>>);

pub const TRAY_ID: &str = "main-tray";

#[tauri::command]
pub async fn discover_devices() -> Result<Vec<RokuDevice>, String> {
  Ok(discovery::discover().await)
}

#[tauri::command]
pub async fn get_status(ip: String) -> Result<DeviceStatus, String> {
  let ip = ecp::validate_ip(&ip)?;
  let (info, app, player) = tokio::join!(ecp::device_info(ip), ecp::active_app(ip), ecp::media_player(ip));

  let errors = [info.as_ref().err(), app.as_ref().err(), player.as_ref().err()];
  if errors.iter().all(|e| matches!(e, Some(EcpError::Unreachable))) {
    return Err(EcpError::Unreachable.to_string());
  }
  let limited = errors.iter().any(|e| matches!(e, Some(EcpError::Forbidden)));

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
pub async fn get_app_icon(ip: String, app_id: String, cache: State<'_, IconCache>) -> Result<String, String> {
  let addr = ecp::validate_ip(&ip)?;
  ecp::validate_app_id(&app_id)?;
  let key = (addr.to_string(), app_id.clone());
  if let Some(url) = cache.0.lock().map_err(|_| "Cache de ícones indisponível")?.get(&key) {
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
pub fn set_tray_tooltip(app: AppHandle, text: String) -> Result<(), String> {
  let tray = app.tray_by_id(TRAY_ID).ok_or("Ícone da bandeja não encontrado")?;
  let text: String = text.chars().take(120).collect();
  tray
    .set_tooltip(Some(text))
    .map_err(|e| format!("Falha ao atualizar a dica da bandeja: {e}"))
}
