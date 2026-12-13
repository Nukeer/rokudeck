//! Iniciar com o Windows (`tauri-plugin-autostart`, lado Rust).
//!
//! A entrada de inicialização do sistema segue `settings.autostart.enabled`
//! (as configurações vencem: no `setup` o estado do sistema é reconciliado).
//! A entrada abre o app com [`MINIMIZED_ARG`]; com `startMinimized`, a janela
//! (criada invisível em `tauri.conf.json`) fica escondida na bandeja.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, State, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

use crate::i18n::Msg;
use crate::settings::SettingsState;

/// Argumento passado pela entrada de inicialização do sistema.
pub const MINIMIZED_ARG: &str = "--minimized";

/// Configurações de inicialização (`settings.autostart`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutostartSettings {
  /// Iniciar o RokuDeck junto com o Windows (desligado por padrão).
  pub enabled: bool,
  /// Ao iniciar com o Windows, ficar só na bandeja (sem mostrar a janela).
  pub start_minimized: bool,
}

impl Default for AutostartSettings {
  fn default() -> Self {
    Self {
      enabled: false,
      start_minimized: true,
    }
  }
}

impl AutostartSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    Ok(())
  }
}

/// Se a janela deve começar escondida: só quando aberto pela entrada de
/// inicialização (com [`MINIMIZED_ARG`]) e `startMinimized` ligado.
pub fn should_start_hidden<I, S>(args: I, start_minimized: bool) -> bool
where
  I: IntoIterator<Item = S>,
  S: AsRef<str>,
{
  start_minimized && args.into_iter().any(|a| a.as_ref() == MINIMIZED_ARG)
}

/// Estado real da entrada no sistema e a última falha ao alterá-la.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
  /// Se a entrada de inicialização existe no sistema agora.
  pub os_enabled: bool,
  pub error: Option<String>,
}

#[derive(Default)]
pub struct AutostartState(Mutex<Option<Msg>>);

pub fn plugin() -> TauriPlugin<Wry> {
  tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec![MINIMIZED_ARG]))
}

/// Chamado no `setup`: mostra a janela (exceto ao iniciar minimizado) e
/// reconcilia a entrada do sistema com as configurações.
pub fn init(app: &AppHandle) {
  let settings = app.state::<SettingsState>().get().autostart;
  // Primeiro a janela: nada abaixo pode deixá-la invisível por engano.
  if !should_start_hidden(std::env::args(), settings.start_minimized) {
    crate::tray::show_main_window(app);
  }
  app.manage(AutostartState::default());
  sync(app, settings.enabled);
}

pub fn on_settings_changed(app: &AppHandle, old: &AutostartSettings, new: &AutostartSettings) {
  if old.enabled != new.enabled {
    sync(app, new.enabled);
  }
}

/// Liga/desliga a entrada do sistema para casar com `enabled`.
fn sync(app: &AppHandle, enabled: bool) {
  let manager = app.autolaunch();
  let result = match manager.is_enabled() {
    Ok(current) if current == enabled => Ok(()),
    _ if enabled => manager.enable(),
    _ => manager.disable(),
  };
  let error = result.err().map(|e| {
    log::warn!("falha ao ajustar a inicialização com o sistema: {e}");
    Msg::AutostartFailed(e.to_string())
  });
  if let Some(state) = app.try_state::<AutostartState>()
    && let Ok(mut guard) = state.0.lock()
  {
    *guard = error;
  }
}

#[tauri::command]
pub fn get_autostart_status(
  app: AppHandle,
  state: State<'_, AutostartState>,
  settings: State<'_, SettingsState>,
) -> AutostartStatus {
  let lang = settings.lang();
  AutostartStatus {
    os_enabled: app.autolaunch().is_enabled().unwrap_or(false),
    error: state
      .0
      .lock()
      .ok()
      .and_then(|e| e.as_ref().map(|m| m.tr(lang))),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::{Settings, apply_patch};
  use serde_json::json;

  #[test]
  fn defaults() {
    let s = AutostartSettings::default();
    assert!(!s.enabled);
    assert!(s.start_minimized);
    let v = serde_json::to_value(Settings::default()).unwrap();
    assert_eq!(
      v["autostart"],
      json!({ "enabled": false, "startMinimized": true })
    );
    let next = apply_patch(
      &Settings::default(),
      json!({ "autostart": { "enabled": true } }),
    )
    .unwrap();
    assert!(next.autostart.enabled && next.autostart.start_minimized);
  }

  #[test]
  fn minimized_arg_parsing() {
    let exe = "C:\\RokuDeck\\rokudeck.exe";
    assert!(should_start_hidden([exe, "--minimized"], true));
    assert!(!should_start_hidden([exe, "--minimized"], false));
    assert!(!should_start_hidden([exe], true));
    assert!(!should_start_hidden([exe, "--minimizedx"], true));
    assert!(!should_start_hidden([exe, "minimized"], true));
    assert!(should_start_hidden(
      vec![exe.to_string(), "--other".into(), "--minimized".into()],
      true
    ));
  }
}
