mod commands;
mod discovery;
mod ecp;
mod known;
mod wol;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WindowEvent};

/// Mostra, restaura e foca a janela principal.
fn show_main_window(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
  }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
  let show = MenuItem::with_id(app, "show", "Mostrar", true, None::<&str>)?;
  let quit = MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?;
  let menu = Menu::with_items(app, &[&show, &quit])?;

  let mut builder = TrayIconBuilder::with_id(commands::TRAY_ID)
    .tooltip("RokuDeck")
    .menu(&menu)
    .show_menu_on_left_click(false)
    .on_menu_event(|app, event| match event.id().as_ref() {
      "show" => show_main_window(app),
      "quit" => app.exit(0),
      _ => {}
    })
    .on_tray_icon_event(|tray, event| {
      if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
      } = event
      {
        show_main_window(tray.app_handle());
      }
    });
  if let Some(icon) = app.default_window_icon() {
    builder = builder.icon(icon.clone());
  }
  builder.build(app)?;
  Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .manage(commands::IconCache::default())
    .manage(known::KnownDevices::default())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      setup_tray(app)?;
      Ok(())
    })
    .on_window_event(|window, event| {
      // Fechar a janela principal apenas a esconde na bandeja; "Sair" encerra.
      if let WindowEvent::CloseRequested { api, .. } = event
        && window.label() == "main"
      {
        api.prevent_close();
        let _ = window.hide();
      }
    })
    .invoke_handler(tauri::generate_handler![
      commands::discover_devices,
      commands::get_status,
      commands::get_apps,
      commands::get_app_icon,
      commands::send_key,
      commands::send_text,
      commands::launch_app,
      commands::set_tray_tooltip,
      commands::search_browse,
      commands::launch_content,
      commands::key_down,
      commands::key_up,
      commands::get_tv_channels,
      commands::get_active_tv_channel,
      commands::launch_tv_channel,
      commands::get_known_devices,
      commands::wake_device,
    ])
    .run(tauri::generate_context!())
    .expect("erro ao iniciar o aplicativo Tauri");
}
