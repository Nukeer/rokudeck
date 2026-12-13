mod commands;
mod discovery;
mod ecp;
mod i18n;
mod known;
mod settings;
mod storage;
mod tray;
mod wol;

// Módulos de funcionalidades: uma linha cada, separadas por linha em branco.
// [autostart]: mod autostart;

// [parental]: mod parental;

// [shortcuts]: mod shortcuts;

// [sleepTimer]: mod sleep_timer;

// [updater]: mod updater;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let builder = tauri::Builder::default();

  // Plugins de funcionalidades: uma linha cada, separadas por linha em branco.
  // [shortcuts]: let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());

  // [autostart]: let builder = builder.plugin(tauri_plugin_autostart::init(...));

  // [updater]: let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

  builder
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
      // Configurações primeiro: o resto (bandeja, funcionalidades) depende delas.
      let state = settings::SettingsState::load(app.handle());
      let lang = state.lang();
      app.manage(state);
      tray::setup(app, lang)?;

      // Inicialização de funcionalidades (leem `app.state::<settings::SettingsState>()`):
      // [autostart]: autostart::init(app.handle());

      // [parental]: parental::init(app.handle());

      // [shortcuts]: shortcuts::init(app.handle());

      // [sleepTimer]: sleep_timer::init(app.handle());

      // [updater]: updater::init(app.handle());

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
      settings::get_settings,
      settings::update_settings,
      settings::get_system_language,
      // Comandos de funcionalidades: um bloco cada, separados por linha em branco.
      // [parental]

      // [shortcuts]

      // [sleepTimer]

      // [updater]
    ])
    .run(tauri::generate_context!())
    .expect("erro ao iniciar o aplicativo Tauri");
}
