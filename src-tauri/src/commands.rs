//! Comandos Tauri expostos ao frontend.
//!
//! Os erros voltam como texto no idioma do usuário: cada comando lê o idioma
//! de `SettingsState` e converte com `tr_err(lang)` (ver `i18n.rs`).

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::Mutex;

use base64::Engine;
use tauri::{AppHandle, State};

use crate::discovery;
use crate::ecp::{self, ActiveTvChannel, AppInfo, DeviceStatus, EcpError, RokuDevice, TvChannel};
use crate::i18n::{Lang, Msg, TrResult};
use crate::known::{KnownDevice, KnownDevices};
use crate::settings::SettingsState;
use crate::tray::TRAY_ID;
use crate::wol;

/// Cache de ícones: (ip, appId) -> data URL.
#[derive(Default)]
pub struct IconCache(pub Mutex<HashMap<(String, String), String>>);

/// Atualiza `known_devices.json`; falhas de disco não devem quebrar o controle.
pub(crate) fn remember(app: &AppHandle, known: &KnownDevices, devices: &[RokuDevice]) {
  if let Err(e) = known.upsert(app, devices) {
    log::warn!("{}", e.tr(Lang::PtBr));
  }
}

#[tauri::command]
pub async fn discover_devices(
  app: AppHandle,
  known: State<'_, KnownDevices>,
) -> Result<Vec<RokuDevice>, String> {
  let devices = discovery::discover().await;
  log::info!("descoberta: {} dispositivo(s) encontrado(s)", devices.len());
  remember(&app, &known, &devices);
  Ok(devices)
}

/// Lê o estado da TV (device-info, app ativo e player em paralelo). Devolve
/// também o device-info, quando respondeu, para atualizar os conhecidos.
/// Usado por [`get_status`] e pelas integrações (`integrations::control`).
pub(crate) async fn fetch_status(ip: Ipv4Addr) -> Result<(DeviceStatus, Option<RokuDevice>), Msg> {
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
    return Err(Msg::TvUnreachable);
  }
  let limited = errors
    .iter()
    .any(|e| matches!(e, Some(EcpError::Forbidden)));
  let info = info.ok();

  let status = DeviceStatus {
    power_mode: info
      .as_ref()
      .map(|d| d.power_mode.clone())
      .filter(|p| !p.is_empty()),
    active_app: app.ok().flatten(),
    player: player.ok().flatten(),
    limited,
  };
  Ok((status, info))
}

#[tauri::command]
pub async fn get_status(
  handle: AppHandle,
  known: State<'_, KnownDevices>,
  settings: State<'_, SettingsState>,
  ip: String,
) -> Result<DeviceStatus, String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  let (status, info) = fetch_status(ip).await.tr_err(lang)?;
  if let Some(d) = &info {
    remember(&handle, &known, std::slice::from_ref(d));
  }
  Ok(status)
}

#[tauri::command]
pub async fn get_apps(
  settings: State<'_, SettingsState>,
  ip: String,
) -> Result<Vec<AppInfo>, String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::apps(ip).await.tr_err(lang)
}

#[tauri::command]
pub async fn get_app_icon(
  ip: String,
  app_id: String,
  cache: State<'_, IconCache>,
  settings: State<'_, SettingsState>,
) -> Result<String, String> {
  let lang = settings.lang();
  let addr = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::validate_app_id(&app_id).tr_err(lang)?;
  let key = (addr.to_string(), app_id.clone());
  if let Some(url) = cache
    .0
    .lock()
    .map_err(|_| Msg::IconCacheUnavailable.tr(lang))?
    .get(&key)
  {
    return Ok(url.clone());
  }
  let (content_type, bytes) = ecp::app_icon(addr, &app_id).await.tr_err(lang)?;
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
pub async fn send_key(
  settings: State<'_, SettingsState>,
  ip: String,
  key: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  let key = ecp::validate_key(&key).tr_err(lang)?;
  ecp::keypress(ip, key).await.tr_err(lang)
}

#[tauri::command]
pub async fn send_text(
  settings: State<'_, SettingsState>,
  ip: String,
  text: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  if text.chars().count() > 500 {
    return Err(Msg::TextTooLong.tr(lang));
  }
  ecp::send_text(ip, &text).await.tr_err(lang)
}

#[tauri::command]
pub async fn launch_app(
  settings: State<'_, SettingsState>,
  ip: String,
  app_id: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::validate_app_id(&app_id).tr_err(lang)?;
  ecp::launch(ip, &app_id).await.tr_err(lang)
}

#[tauri::command]
pub async fn search_browse(
  settings: State<'_, SettingsState>,
  ip: String,
  keyword: String,
  provider_id: Option<String>,
  launch: bool,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  let keyword = ecp::validate_keyword(&keyword).tr_err(lang)?;
  if let Some(p) = &provider_id {
    ecp::validate_app_id(p).tr_err(lang)?;
  }
  ecp::search_browse(ip, keyword, provider_id.as_deref(), launch)
    .await
    .tr_err(lang)
}

#[tauri::command]
pub async fn launch_content(
  settings: State<'_, SettingsState>,
  ip: String,
  app_id: String,
  content_id: String,
  media_type: Option<String>,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::validate_app_id(&app_id).tr_err(lang)?;
  ecp::validate_content_id(&content_id).tr_err(lang)?;
  let media_type = media_type
    .as_deref()
    .map(ecp::validate_media_type)
    .transpose()
    .tr_err(lang)?;
  ecp::launch_content(ip, &app_id, &content_id, media_type)
    .await
    .tr_err(lang)
}

#[tauri::command]
pub async fn key_down(
  settings: State<'_, SettingsState>,
  ip: String,
  key: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  let key = ecp::validate_key(&key).tr_err(lang)?;
  ecp::keydown(ip, key).await.tr_err(lang)
}

#[tauri::command]
pub async fn key_up(
  settings: State<'_, SettingsState>,
  ip: String,
  key: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  let key = ecp::validate_key(&key).tr_err(lang)?;
  ecp::keyup(ip, key).await.tr_err(lang)
}

#[tauri::command]
pub async fn get_tv_channels(
  settings: State<'_, SettingsState>,
  ip: String,
) -> Result<Vec<TvChannel>, String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::tv_channels(ip).await.tr_err(lang)
}

#[tauri::command]
pub async fn get_active_tv_channel(
  settings: State<'_, SettingsState>,
  ip: String,
) -> Result<Option<ActiveTvChannel>, String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::active_tv_channel(ip).await.tr_err(lang)
}

#[tauri::command]
pub async fn launch_tv_channel(
  settings: State<'_, SettingsState>,
  ip: String,
  channel: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let ip = ecp::validate_ip(&ip).tr_err(lang)?;
  ecp::validate_channel(&channel).tr_err(lang)?;
  ecp::launch_tv_channel(ip, &channel).await.tr_err(lang)
}

#[tauri::command]
pub fn get_known_devices(
  app: AppHandle,
  known: State<'_, KnownDevices>,
  settings: State<'_, SettingsState>,
) -> Result<Vec<KnownDevice>, String> {
  known.list(&app).tr_err(settings.lang())
}

/// Envia os magic packets de Wake-on-LAN para cada MAC conhecido do
/// dispositivo. Devolve o último IP conhecido (válido), para quem chama
/// tentar `PowerOn` via ECP em seguida. Usado por [`wake_device`] e pelos
/// agendamentos (`schedules.rs`).
pub(crate) async fn send_wake_packets(device: &KnownDevice) -> Result<Option<Ipv4Addr>, Msg> {
  let macs: Vec<[u8; 6]> = device
    .macs
    .iter()
    .filter_map(|m| wol::parse_mac(m))
    .collect();
  if macs.is_empty() {
    return Err(Msg::NoKnownMac(device.name.clone()));
  }
  let last_ip = ecp::validate_ip(&device.last_ip).ok();
  let locals = discovery::local_ipv4s();
  log::info!(
    "Wake-on-LAN para {} (MACs: {})",
    device.serial,
    device
      .macs
      .iter()
      .map(|m| crate::diagnostics::mask_mac(m))
      .collect::<Vec<_>>()
      .join(", ")
  );
  if wol::send_magic_packets(&macs, last_ip, &locals).await == 0 {
    log::warn!("Wake-on-LAN: nenhum pacote enviado");
    return Err(Msg::WolSendFailed);
  }
  Ok(last_ip)
}

/// Acorda a TV: magic packets para cada MAC conhecido e, em seguida, tenta
/// `PowerOn` via ECP (TVs em modo de espera com inicialização rápida).
#[tauri::command]
pub async fn wake_device(
  app: AppHandle,
  known: State<'_, KnownDevices>,
  settings: State<'_, SettingsState>,
  serial: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let device = known
    .get(&app, &serial)
    .tr_err(lang)?
    .ok_or_else(|| Msg::UnknownDevice(serial.clone()).tr(lang))?;
  let device = crate::devices::aliased(&app, device); // [devices] nome exibido nas mensagens
  if let Some(ip) = send_wake_packets(&device).await.tr_err(lang)? {
    let _ = ecp::keypress(ip, "PowerOn").await;
  }
  Ok(())
}

#[tauri::command]
pub fn set_tray_tooltip(
  app: AppHandle,
  settings: State<'_, SettingsState>,
  text: String,
) -> Result<(), String> {
  let lang = settings.lang();
  let tray = app
    .tray_by_id(TRAY_ID)
    .ok_or_else(|| Msg::TrayIconNotFound.tr(lang))?;
  let text: String = text.chars().take(120).collect();
  tray
    .set_tooltip(Some(text))
    .map_err(|e| Msg::TrayTooltipFailed(e.to_string()).tr(lang))
}
