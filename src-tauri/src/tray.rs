//! Ícone da bandeja do sistema: menu "Mostrar"/"Sair" (traduzido) e clique
//! esquerdo para mostrar a janela.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::i18n::{Lang, Msg};

pub const TRAY_ID: &str = "main-tray";

/// Mostra, restaura e foca a janela principal.
pub fn show_main_window(app: &AppHandle) {
  if let Some(window) = app.get_webview_window("main") {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
  }
}

/// Monta o menu da bandeja no idioma pedido. Novos itens (ex.: timer de
/// desligamento) entram aqui, com o id tratado em `on_menu_event` abaixo.
fn build_menu<R: Runtime, M: Manager<R>>(app: &M, lang: Lang) -> tauri::Result<Menu<R>> {
  let show = MenuItem::with_id(app, "show", Msg::TrayShow.tr(lang), true, None::<&str>)?;
  let quit = MenuItem::with_id(app, "quit", Msg::TrayQuit.tr(lang), true, None::<&str>)?;
  Menu::with_items(app, &[&show, &quit])
}

pub fn setup(app: &tauri::App, lang: Lang) -> tauri::Result<()> {
  let menu = build_menu(app, lang)?;
  let mut builder = TrayIconBuilder::with_id(TRAY_ID)
    .tooltip("RokuDeck")
    .menu(&menu)
    .show_menu_on_left_click(false)
    .on_menu_event(|app, event| match event.id().as_ref() {
      "show" => show_main_window(app),
      "quit" => {
        crate::persist_on_exit(app);
        app.exit(0);
      }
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

/// Remonta o menu (ex.: após trocar o idioma).
pub fn refresh_menu(app: &AppHandle, lang: Lang) {
  let Some(tray) = app.tray_by_id(TRAY_ID) else {
    return;
  };
  match build_menu(app, lang) {
    Ok(menu) => {
      if let Err(e) = tray.set_menu(Some(menu)) {
        log::warn!("falha ao atualizar o menu da bandeja: {e}");
      }
    }
    Err(e) => log::warn!("falha ao montar o menu da bandeja: {e}"),
  }
}
