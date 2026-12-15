mod commands;
mod discovery;
mod e2e;
mod ecp;
mod i18n;
mod known;
mod settings;
mod storage;
mod tray;
mod wol;

// Módulos de funcionalidades: uma linha cada, separadas por linha em branco.
mod autostart; // [autostart]

mod devices; // [devices]

mod diagnostics; // [diagnostics]

mod history; // [history]
mod onboarding; // [onboarding]

mod integrations; // [integrations]

mod macros; // [macros]
mod notifications; // [notifications]

mod parental; // [parental]

mod ecp2; // [realtime]

mod schedules; // [schedules]

mod shortcuts; // [shortcuts]

mod sleep_timer; // [sleepTimer]

mod updater;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

/// Grava o estado pendente antes de encerrar (idempotente: pode ser chamado
/// mais de uma vez). Chamado em `RunEvent::Exit` — que no Windows também vem
/// do desligamento/saída da sessão (`WM_ENDSESSION`, tratado pelo tao) — e em
/// "Sair" na bandeja.
pub(crate) fn persist_on_exit(app: &AppHandle) {
  history::flush(app); // [history]

  parental::flush(app); // [parental]

  ecp2::shutdown(app); // [realtime] fecha as conexões ECP-2

  sleep_timer::persist(app); // [sleepTimer]
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  // [diagnostics] log em arquivo primeiro, para registrar a inicialização dos demais plugins.
  let builder = tauri::Builder::default().plugin(diagnostics::plugin());

  // Plugins de funcionalidades: uma linha cada, separadas por linha em branco.
  let builder = builder.plugin(shortcuts::plugin()); // [shortcuts]

  let builder = builder.plugin(autostart::plugin()); // [autostart]

  let builder = builder.plugin(notifications::plugin()); // [notifications]

  let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

  builder
    .manage(commands::IconCache::default())
    .manage(known::KnownDevices::default())
    .manage(diagnostics::FrontendLogLimiter::default()) // [diagnostics]
    .setup(|app| {
      // Configurações primeiro: o resto (bandeja, funcionalidades) depende delas.
      let state = settings::SettingsState::load(app.handle());
      let lang = state.lang();
      let theme = state.get().theme;
      app.manage(state);
      settings::apply_window_theme(app.handle(), theme); // [theme] barra de título nativa
      tray::setup(app, lang)?;

      // Inicialização de funcionalidades (leem `app.state::<settings::SettingsState>()`):
      diagnostics::init(app.handle()); // [diagnostics] nível do log, hook de panic, versão/SO

      autostart::init(app.handle()); // [autostart] (mostra a janela, exceto ao iniciar minimizado)

      history::init(app.handle()); // [history]

      integrations::init(app.handle()); // [integrations] (API local + MQTT)

      macros::init(app.handle()); // [macros]
      notifications::init(app.handle()); // [notifications] (clique + monitor de TV ligou/programa)

      parental::init(app.handle()); // [parental]

      ecp2::init(app.handle()); // [realtime] (só conecta se ativado)

      schedules::init(app.handle()); // [schedules]

      shortcuts::init(app.handle()); // [shortcuts]

      sleep_timer::init(app.handle()); // [sleepTimer]

      updater::init(app.handle());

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
      // [devices]
      devices::forget_device,
      // [parental]
      parental::get_parental_usage,
      parental::reset_parental_usage,
      // [realtime]
      ecp2::get_realtime_status,
      // [schedules]
      schedules::run_schedule_now,
      schedules::get_schedule_history,
      schedules::get_next_schedule_runs,
      // [shortcuts]
      shortcuts::set_shortcut_target,
      shortcuts::get_shortcut_status,
      autostart::get_autostart_status,
      // [sleepTimer]
      sleep_timer::start_sleep_timer,
      sleep_timer::cancel_sleep_timer,
      sleep_timer::get_sleep_timers,
      sleep_timer::take_expired_sleep_timers,
      // [updater]
      updater::check_for_update,
      updater::install_update,
      updater::get_app_version,
      // [diagnostics]
      diagnostics::log_frontend,
      diagnostics::open_log_folder,
      diagnostics::export_logs,
      // [history]
      history::get_usage_history,
      history::clear_usage_history,
      history::export_usage_history_csv,
      // [integrations]
      integrations::get_integrations_status,
      integrations::regenerate_local_api_token,
      integrations::test_mqtt_connection,
      // [macros]
      macros::commands::run_macro,
      macros::commands::cancel_macro,
      macros::commands::get_running_macros,
      // [notifications]
      notifications::send_test_notification,
    ])
    .build(tauri::generate_context!())
    .expect("erro ao iniciar o aplicativo Tauri")
    .run(|app, event| {
      if let RunEvent::Exit = event {
        persist_on_exit(app);
      }
    });
}
