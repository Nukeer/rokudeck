//! Atalhos globais de teclado: funcionam com a janela minimizada ou escondida
//! na bandeja. Cada ação manda uma tecla ECP para a TV selecionada na
//! interface (`targetSerial`, atualizado pelo frontend com
//! `set_shortcut_target`), traz a janela para frente ou executa uma macro
//! nessa TV (`macroBindings`: id da macro → atalho; só com as macros ativadas
//! e para macros que existem; no status, a ação aparece como `macro:<id>`).
//!
//! Os atalhos são registrados pelo lado Rust do `tauri-plugin-global-shortcut`
//! (sem permissões no frontend). Falhas de registro (atalho em uso por outro
//! programa, reservado pelo sistema...) não derrubam o app: ficam em
//! [`get_shortcut_status`] e no evento [`SHORTCUT_STATUS_EVENT`].

use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::ecp;
use crate::i18n::{Lang, Msg};
use crate::known::KnownDevices;
use crate::macros::{MacroOrigin, MacrosSettings};
use crate::settings::{Settings, SettingsState};

/// Evento emitido (com a lista de [`ShortcutStatus`]) após cada (re)registro.
pub const SHORTCUT_STATUS_EVENT: &str = "shortcut-status";

/// O que um atalho faz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
  /// Tecla ECP enviada à TV alvo.
  Key(&'static str),
  /// Mostra, restaura e foca a janela do RokuDeck.
  ShowWindow,
}

/// Ações disponíveis, na ordem exibida: (id em `bindings`, ação, atalho padrão).
/// Padrões evitam Ctrl+Alt+setas (rotação de tela da Intel), Ctrl+Alt+F12
/// (painel da Intel) e Ctrl+Alt+letra/número (AltGr em teclados ABNT2 e
/// internacionais digita caracteres com essas combinações). "Ligar/desligar"
/// começa sem atalho para não desligar a TV por acidente.
pub const ACTIONS: &[(&str, Action, &str)] = &[
  ("playPause", Action::Key("Play"), "Ctrl+Alt+Space"),
  ("volumeUp", Action::Key("VolumeUp"), "Ctrl+Alt+PageUp"),
  ("volumeDown", Action::Key("VolumeDown"), "Ctrl+Alt+PageDown"),
  ("mute", Action::Key("VolumeMute"), "Ctrl+Alt+End"),
  ("rev", Action::Key("Rev"), "Ctrl+Alt+F7"),
  ("instantReplay", Action::Key("InstantReplay"), "Ctrl+Alt+F8"),
  ("fwd", Action::Key("Fwd"), "Ctrl+Alt+F9"),
  ("home", Action::Key("Home"), "Ctrl+Alt+Home"),
  ("back", Action::Key("Back"), "Ctrl+Alt+Backspace"),
  ("power", Action::Key("Power"), ""),
  ("showWindow", Action::ShowWindow, "Ctrl+Alt+F10"),
];

/// Tamanho máximo do texto de um atalho e do serial da TV alvo.
const MAX_LEN: usize = 64;

/// Prefixo do id (no status) de um atalho ligado a uma macro: `macro:<id>`.
pub const MACRO_PREFIX: &str = "macro:";

/// Destino de um atalho registrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
  Action(Action),
  /// Id da macro.
  Macro(String),
}

/// Um atalho efetivo: id (ação ou `macro:<id>`), destino, atalho ("" = sem
/// atalho) e nome para mensagens (id da ação ou nome da macro).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
  pub id: String,
  pub target: Target,
  pub accel: String,
  pub label: String,
}

/// Configurações dos atalhos globais (`settings.shortcuts`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsSettings {
  /// Desligado por padrão: atalhos globais "roubam" combinações de todo o sistema.
  pub enabled: bool,
  /// Ação → atalho ("Ctrl+Alt+Space"). Texto vazio = ação sem atalho; ação
  /// ausente = atalho padrão. Ids desconhecidos são ignorados.
  pub bindings: BTreeMap<String, String>,
  /// Id da macro → atalho. Ausente ou "" = sem atalho. Atalhos de macros
  /// que não existem mais são ignorados (a interface os remove ao excluir).
  pub macro_bindings: BTreeMap<String, String>,
  /// Serial da TV que recebe os comandos (a selecionada na interface).
  pub target_serial: Option<String>,
}

impl Default for ShortcutsSettings {
  fn default() -> Self {
    Self {
      enabled: false,
      bindings: default_bindings(),
      macro_bindings: BTreeMap::new(),
      target_serial: None,
    }
  }
}

pub fn default_bindings() -> BTreeMap<String, String> {
  ACTIONS
    .iter()
    .map(|(id, _, accel)| (id.to_string(), accel.to_string()))
    .collect()
}

/// Erro de validação de um atalho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccelError {
  /// Texto que não é um atalho reconhecido.
  Invalid,
  /// Falta Ctrl, Alt ou Win (Shift sozinho bloquearia a digitação).
  NeedsModifier,
}

/// Interpreta e valida um atalho. Exige Ctrl, Alt ou Win.
pub fn parse_accelerator(accel: &str) -> Result<Shortcut, AccelError> {
  if accel.len() > MAX_LEN {
    return Err(AccelError::Invalid);
  }
  let shortcut = Shortcut::from_str(accel.trim()).map_err(|_| AccelError::Invalid)?;
  if !shortcut
    .mods
    .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER)
  {
    return Err(AccelError::NeedsModifier);
  }
  Ok(shortcut)
}

impl ShortcutsSettings {
  /// Atalho efetivo de cada ação (na ordem de [`ACTIONS`]); "" = sem atalho.
  pub fn effective(&self) -> Vec<(&'static str, Action, String)> {
    ACTIONS
      .iter()
      .map(|(id, action, default)| {
        let accel = self
          .bindings
          .get(*id)
          .map(|s| s.trim().to_string())
          .unwrap_or_else(|| default.to_string());
        (*id, *action, accel)
      })
      .collect()
  }

  /// Todos os atalhos efetivos: as ações fixas (ordem de [`ACTIONS`]) e os
  /// das macros que existem em `macros` (na ordem das macros), mesmo vazios.
  pub fn all_bindings(&self, macros: &MacrosSettings) -> Vec<Binding> {
    let fixed = self
      .effective()
      .into_iter()
      .map(|(id, action, accel)| Binding {
        id: id.to_string(),
        target: Target::Action(action),
        accel,
        label: id.to_string(),
      });
    let macros = macros.items.iter().filter_map(|m| {
      let accel = self.macro_bindings.get(&m.id)?.trim().to_string();
      Some(Binding {
        id: format!("{MACRO_PREFIX}{}", m.id),
        target: Target::Macro(m.id.clone()),
        accel,
        label: m.name.trim().to_string(),
      })
    });
    fixed.chain(macros).collect()
  }

  /// Atalhos a registrar: os não vazios; os de macros só com as macros ativadas.
  pub fn registrations(&self, macros: &MacrosSettings) -> Vec<Binding> {
    self
      .all_bindings(macros)
      .into_iter()
      .filter(|b| !b.accel.is_empty())
      .filter(|b| macros.enabled || matches!(b.target, Target::Action(_)))
      .collect()
  }

  /// Atalhos válidos e sem repetição (entre ações e macros); serial com
  /// tamanho razoável; ids de macro bem formados.
  pub fn validate(&self, macros: &MacrosSettings) -> Result<(), Msg> {
    if let Some(serial) = &self.target_serial
      && (serial.len() > MAX_LEN || serial.chars().any(|c| c.is_control()))
    {
      return Err(Msg::ShortcutTargetInvalid);
    }
    if self.macro_bindings.len() > crate::macros::MAX_MACROS {
      return Err(Msg::MacrosTooMany(crate::macros::MAX_MACROS));
    }
    if let Some(id) = self
      .macro_bindings
      .keys()
      .find(|id| !crate::macros::valid_id(id))
    {
      return Err(Msg::MacroInvalidId(id.chars().take(MAX_LEN).collect()));
    }
    let mut seen: HashMap<u32, String> = HashMap::new();
    for b in self.all_bindings(macros) {
      if b.accel.is_empty() {
        continue;
      }
      let shortcut = parse_accelerator(&b.accel).map_err(|e| match e {
        AccelError::Invalid => Msg::ShortcutInvalid(b.accel.clone()),
        AccelError::NeedsModifier => Msg::ShortcutNeedsModifier(b.accel.clone()),
      })?;
      if let Some(other) = seen.insert(shortcut.id(), b.label.clone()) {
        return Err(Msg::ShortcutDuplicate(b.accel, other, b.label));
      }
    }
    Ok(())
  }
}

/// Resultado do registro de uma ação, para a interface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutStatus {
  pub action: String,
  pub accelerator: String,
  pub ok: bool,
  pub error: Option<String>,
}

/// Registro atual: id do atalho → ação, e o resultado por ação (com a
/// mensagem ainda não traduzida, para seguir o idioma atual).
#[derive(Default)]
pub struct ShortcutsState {
  actions: Mutex<HashMap<u32, Target>>,
  status: Mutex<Vec<(String, String, Option<Msg>)>>,
}

impl ShortcutsState {
  fn status(&self, lang: Lang) -> Vec<ShortcutStatus> {
    self
      .status
      .lock()
      .map(|list| {
        list
          .iter()
          .map(|(action, accel, err)| ShortcutStatus {
            action: action.clone(),
            accelerator: accel.clone(),
            ok: err.is_none(),
            error: err.as_ref().map(|m| m.tr(lang)),
          })
          .collect()
      })
      .unwrap_or_default()
  }
}

/// Plugin com o tratador único de todos os atalhos (registrado em `lib.rs`).
pub fn plugin() -> TauriPlugin<Wry> {
  tauri_plugin_global_shortcut::Builder::new()
    .with_handler(|app, shortcut, event| {
      if event.state == ShortcutState::Pressed {
        on_shortcut(app, shortcut);
      }
    })
    .build()
}

/// Chamado no `setup`: registra os atalhos das configurações salvas.
pub fn init(app: &AppHandle) {
  app.manage(ShortcutsState::default());
  let settings = app.state::<SettingsState>().get();
  apply(app, &settings.shortcuts, &settings.macros);
}

/// Re-registra só quando algo que afeta o registro mudou (não o alvo):
/// atalhos, macros criadas/excluídas ou as macros ligadas/desligadas.
pub fn on_settings_changed(app: &AppHandle, old: &Settings, new: &Settings) {
  if old.shortcuts.enabled != new.shortcuts.enabled
    || old.shortcuts.registrations(&old.macros) != new.shortcuts.registrations(&new.macros)
  {
    apply(app, &new.shortcuts, &new.macros);
  }
}

/// Remove os atalhos deste app e registra os configurados (se ativados).
fn apply(app: &AppHandle, settings: &ShortcutsSettings, macros: &MacrosSettings) {
  let Some(state) = app.try_state::<ShortcutsState>() else {
    return;
  };
  let gs = app.global_shortcut();
  if let Err(e) = gs.unregister_all() {
    log::warn!("falha ao remover atalhos globais: {e}");
  }
  let mut actions = HashMap::new();
  let mut owners: HashMap<u32, String> = HashMap::new();
  let mut status = Vec::new();
  if settings.enabled {
    for Binding {
      id,
      target,
      accel,
      label,
    } in settings.registrations(macros)
    {
      let err = match parse_accelerator(&accel) {
        Err(AccelError::Invalid) => Some(Msg::ShortcutInvalid(accel.clone())),
        Err(AccelError::NeedsModifier) => Some(Msg::ShortcutNeedsModifier(accel.clone())),
        Ok(shortcut) if owners.contains_key(&shortcut.id()) => Some(Msg::ShortcutDuplicate(
          accel.clone(),
          owners[&shortcut.id()].clone(),
          label,
        )),
        Ok(shortcut) => match gs.register(shortcut) {
          Ok(()) => {
            actions.insert(shortcut.id(), target);
            owners.insert(shortcut.id(), label);
            None
          }
          Err(e) => {
            log::warn!("atalho global {accel} ({id}) não registrado: {e}");
            Some(Msg::ShortcutInUse)
          }
        },
      };
      status.push((id, accel, err));
    }
  }
  if let Ok(mut guard) = state.actions.lock() {
    *guard = actions;
  }
  if let Ok(mut guard) = state.status.lock() {
    *guard = status;
  }
  let lang = app.state::<SettingsState>().lang();
  if let Err(e) = app.emit(SHORTCUT_STATUS_EVENT, state.status(lang)) {
    log::warn!("falha ao emitir {SHORTCUT_STATUS_EVENT}: {e}");
  }
}

/// Executa a ação de um atalho pressionado.
fn on_shortcut(app: &AppHandle, shortcut: &Shortcut) {
  let Some(state) = app.try_state::<ShortcutsState>() else {
    return;
  };
  let target = state
    .actions
    .lock()
    .ok()
    .and_then(|m| m.get(&shortcut.id()).cloned());
  match target {
    Some(Target::Action(Action::ShowWindow)) => crate::tray::show_main_window(app),
    Some(Target::Action(Action::Key(key))) => send_to_target(app, key),
    Some(Target::Macro(id)) => run_macro_on_target(app, &id),
    None => {}
  }
}

/// Executa a macro `macro_id` na TV alvo. O fim (ok, falha, cancelada) é
/// avisado por `macros` (evento e notificação); uma recusa ao iniciar (TV já
/// executando uma macro, macros desligadas...) vira notificação aqui.
fn run_macro_on_target(app: &AppHandle, macro_id: &str) {
  let settings = app.state::<SettingsState>().get();
  let Some(serial) = settings.shortcuts.target_serial.clone() else {
    log::info!("atalho global de macro ignorado: nenhuma TV selecionada");
    return;
  };
  if let Err(e) = crate::macros::spawn_macro(app, macro_id, &serial, MacroOrigin::Shortcut) {
    let lang = settings.lang();
    log::warn!("atalho global: macro {macro_id} não iniciada em {serial}: {e:?}");
    let name = settings
      .macros
      .find(macro_id)
      .map(|m| m.name.clone())
      .unwrap_or_else(|| macro_id.to_string());
    let device = match app.state::<KnownDevices>().get(app, &serial) {
      Ok(Some(d)) => d.name,
      _ => serial.clone(),
    };
    // [notifications]
    crate::notifications::macro_finished(
      app,
      MacroOrigin::Shortcut,
      &name,
      &device,
      false,
      Some(&e.tr(lang)),
    );
  }
}

/// Envia `key` à TV alvo, resolvendo o IP pelos dispositivos conhecidos agora
/// (o IP pode ter mudado desde que a TV foi escolhida).
fn send_to_target(app: &AppHandle, key: &'static str) {
  let Some(serial) = app.state::<SettingsState>().get().shortcuts.target_serial else {
    log::info!("atalho global ignorado: nenhuma TV selecionada");
    return;
  };
  let device = match app.state::<KnownDevices>().get(app, &serial) {
    Ok(Some(d)) => d,
    _ => {
      log::warn!("atalho global: TV {serial} não está entre os dispositivos conhecidos");
      return;
    }
  };
  let Ok(ip) = ecp::validate_ip(&device.last_ip) else {
    log::warn!("atalho global: IP inválido para {serial}");
    return;
  };
  tauri::async_runtime::spawn(async move {
    if let Err(e) = ecp::keypress(ip, key).await {
      log::warn!("atalho global: falha ao enviar {key} para {ip}: {e:?}");
    }
  });
}

/// Define a TV que recebe os atalhos (a selecionada na interface). Salva em
/// `settings.shortcuts.targetSerial` pelo mesmo caminho de `update_settings`.
#[tauri::command]
pub fn set_shortcut_target(
  app: AppHandle,
  state: State<'_, SettingsState>,
  serial: Option<String>,
) -> Result<(), String> {
  if state.get().shortcuts.target_serial == serial {
    return Ok(());
  }
  crate::settings::update_settings(
    app.clone(),
    state,
    json!({ "shortcuts": { "targetSerial": serial } }),
  )
  .map(|_| ())
}

/// Resultado do registro de cada atalho ativo (vazio se desativados).
#[tauri::command]
pub fn get_shortcut_status(
  state: State<'_, ShortcutsState>,
  settings: State<'_, SettingsState>,
) -> Vec<ShortcutStatus> {
  state.status(settings.lang())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::{Settings, apply_patch};

  #[test]
  fn defaults() {
    let s = ShortcutsSettings::default();
    assert!(!s.enabled);
    assert_eq!(s.target_serial, None);
    assert!(s.macro_bindings.is_empty());
    assert!(s.validate(&MacrosSettings::default()).is_ok());
    let eff = s.effective();
    assert_eq!(eff.len(), ACTIONS.len());
    for id in [
      "playPause",
      "volumeUp",
      "volumeDown",
      "mute",
      "rev",
      "fwd",
      "instantReplay",
      "home",
      "back",
      "power",
      "showWindow",
    ] {
      assert!(eff.iter().any(|(a, _, _)| *a == id), "falta {id}");
    }
    // Nenhum padrão usa Ctrl+Alt+setas (rotação de tela da Intel).
    for (_, _, accel) in &eff {
      for arrow in ["Up", "Down", "Left", "Right"] {
        assert!(!accel.ends_with(&format!("+{arrow}")), "{accel}");
      }
    }
    // Power começa sem atalho.
    assert!(eff.iter().any(|(a, _, k)| *a == "power" && k.is_empty()));
    // Todas as teclas ECP existem.
    for (_, action, _) in ACTIONS {
      if let Action::Key(k) = action {
        assert!(ecp::VALID_KEYS.contains(k), "{k}");
      }
    }
  }

  #[test]
  fn accelerator_validation() {
    assert!(parse_accelerator("Ctrl+Alt+Space").is_ok());
    assert!(parse_accelerator("ctrl + shift + k").is_ok());
    assert!(parse_accelerator("Super+F5").is_ok());
    assert!(parse_accelerator("Alt+KeyA").is_ok());
    assert_eq!(parse_accelerator("Space"), Err(AccelError::NeedsModifier));
    assert_eq!(parse_accelerator("Shift+A"), Err(AccelError::NeedsModifier));
    assert_eq!(parse_accelerator("Ctrl+Alt"), Err(AccelError::Invalid));
    assert_eq!(parse_accelerator("Ctrl+Banana"), Err(AccelError::Invalid));
    assert_eq!(parse_accelerator("Ctrl+A+B"), Err(AccelError::Invalid));
    assert_eq!(parse_accelerator(""), Err(AccelError::Invalid));
    assert_eq!(
      parse_accelerator(&format!("Ctrl+{}", "A".repeat(80))),
      Err(AccelError::Invalid)
    );
  }

  #[test]
  fn validate_rejects_duplicates_and_invalid() {
    let mut s = ShortcutsSettings::default();
    // Mesmo atalho com grafia diferente também é repetição.
    s.bindings.insert("mute".into(), "control+alt+space".into());
    assert!(matches!(
      s.validate(&MacrosSettings::default()),
      Err(Msg::ShortcutDuplicate(_, a, b)) if a == "playPause" && b == "mute"
    ));
    // Desvincular resolve.
    s.bindings.insert("mute".into(), String::new());
    assert!(s.validate(&MacrosSettings::default()).is_ok());
    s.bindings.insert("home".into(), "Ctrl+Nope".into());
    assert!(matches!(
      s.validate(&MacrosSettings::default()),
      Err(Msg::ShortcutInvalid(_))
    ));
    s.bindings.insert("home".into(), "H".into());
    assert!(matches!(
      s.validate(&MacrosSettings::default()),
      Err(Msg::ShortcutNeedsModifier(_))
    ));
    // Ids desconhecidos (de outra versão) são ignorados.
    let mut s = ShortcutsSettings::default();
    s.bindings.insert("futureAction".into(), "garbage".into());
    assert!(s.validate(&MacrosSettings::default()).is_ok());
    // Serial absurdo.
    s.target_serial = Some("x".repeat(100));
    assert!(matches!(
      s.validate(&MacrosSettings::default()),
      Err(Msg::ShortcutTargetInvalid)
    ));
  }

  #[test]
  fn settings_json_and_patches() {
    let cur = Settings::default();
    let v = serde_json::to_value(&cur).unwrap();
    assert_eq!(v["shortcuts"]["enabled"], json!(false));
    assert_eq!(
      v["shortcuts"]["bindings"]["playPause"],
      json!("Ctrl+Alt+Space")
    );
    assert_eq!(v["shortcuts"]["targetSerial"], json!(null));

    let next = apply_patch(
      &cur,
      json!({ "shortcuts": { "enabled": true, "targetSerial": "X1", "bindings": { "mute": "Ctrl+Shift+M" } } }),
    )
    .unwrap();
    assert!(next.shortcuts.enabled);
    assert_eq!(next.shortcuts.target_serial.as_deref(), Some("X1"));
    assert_eq!(next.shortcuts.bindings["mute"], "Ctrl+Shift+M");
    assert_eq!(next.shortcuts.bindings["playPause"], "Ctrl+Alt+Space");

    // Repetição é recusada pelo update.
    assert!(
      apply_patch(
        &next,
        json!({ "shortcuts": { "bindings": { "home": "Ctrl+Shift+M" } } })
      )
      .is_err()
    );
    // "Restaurar padrões": bindings = null volta ao padrão.
    let reset = apply_patch(&next, json!({ "shortcuts": { "bindings": null } })).unwrap();
    assert_eq!(reset.shortcuts.bindings, default_bindings());
    assert!(reset.shortcuts.enabled);

    // Arquivo antigo sem a ação nova: usa o padrão dela.
    let old: ShortcutsSettings =
      serde_json::from_value(json!({ "bindings": { "playPause": "" } })).unwrap();
    let eff = old.effective();
    assert!(
      eff
        .iter()
        .any(|(a, _, k)| *a == "playPause" && k.is_empty())
    );
    assert!(
      eff
        .iter()
        .any(|(a, _, k)| *a == "volumeUp" && k == "Ctrl+Alt+PageUp")
    );
  }

  fn macros_with(ids: &[&str], enabled: bool) -> MacrosSettings {
    MacrosSettings {
      enabled,
      items: ids
        .iter()
        .map(|id| crate::macros::Macro {
          id: id.to_string(),
          name: format!("Macro {id}"),
          steps: vec![crate::macros::MacroStep::Key { key: "Home".into() }],
          ..Default::default()
        })
        .collect(),
    }
  }

  #[test]
  fn macro_bindings_validation() {
    let macros = macros_with(&["m1", "m2"], true);
    let mut s = ShortcutsSettings::default();
    s.macro_bindings.insert("m1".into(), "Ctrl+Shift+1".into());
    s.macro_bindings.insert("m2".into(), String::new());
    assert!(s.validate(&macros).is_ok());
    // Precisa de modificador e de um atalho reconhecido.
    s.macro_bindings.insert("m2".into(), "Shift+2".into());
    assert!(matches!(
      s.validate(&macros),
      Err(Msg::ShortcutNeedsModifier(_))
    ));
    s.macro_bindings.insert("m2".into(), "Ctrl+Nope".into());
    assert!(matches!(s.validate(&macros), Err(Msg::ShortcutInvalid(_))));
    // Repetição entre duas macros (mostra os nomes)...
    s.macro_bindings
      .insert("m2".into(), "control+shift+1".into());
    assert!(matches!(
      s.validate(&macros),
      Err(Msg::ShortcutDuplicate(_, a, b)) if a == "Macro m1" && b == "Macro m2"
    ));
    // ...e entre uma ação fixa e uma macro.
    s.macro_bindings
      .insert("m2".into(), "Ctrl+Alt+Space".into());
    assert!(matches!(
      s.validate(&macros),
      Err(Msg::ShortcutDuplicate(_, a, b)) if a == "playPause" && b == "Macro m2"
    ));
    // Macro que não existe mais: ignorada (não conta como repetição).
    let only_m1 = macros_with(&["m1"], true);
    assert!(s.validate(&only_m1).is_ok());
    // Id mal formado é recusado.
    let mut bad = ShortcutsSettings::default();
    bad
      .macro_bindings
      .insert("../x".into(), "Ctrl+Shift+9".into());
    assert!(matches!(bad.validate(&macros), Err(Msg::MacroInvalidId(_))));
  }

  #[test]
  fn macro_bindings_registration() {
    let mut s = ShortcutsSettings::default();
    s.macro_bindings.insert("m1".into(), "Ctrl+Shift+1".into());
    s.macro_bindings.insert("m2".into(), String::new());
    s.macro_bindings
      .insert("gone".into(), "Ctrl+Shift+3".into());
    let macros = macros_with(&["m1", "m2"], true);
    let regs = s.registrations(&macros);
    // Ações fixas com atalho (power não tem) + só a macro m1.
    assert_eq!(regs.len(), ACTIONS.len() - 1 + 1);
    let m1 = regs.iter().find(|b| b.id == "macro:m1").unwrap();
    assert_eq!(m1.target, Target::Macro("m1".into()));
    assert_eq!(m1.accel, "Ctrl+Shift+1");
    assert!(
      !regs
        .iter()
        .any(|b| b.id == "macro:m2" || b.id == "macro:gone")
    );
    // Macros desligadas: nenhum atalho de macro.
    let off = macros_with(&["m1", "m2"], false);
    assert!(
      s.registrations(&off)
        .iter()
        .all(|b| matches!(b.target, Target::Action(_)))
    );
    // Excluir a macro muda o registro (re-registra).
    assert_ne!(
      s.registrations(&macros),
      s.registrations(&macros_with(&["m2"], true))
    );
  }

  #[test]
  fn macro_bindings_json_and_patches() {
    let cur = Settings {
      macros: macros_with(&["m1"], true),
      ..Default::default()
    };
    let v = serde_json::to_value(&cur).unwrap();
    assert_eq!(v["shortcuts"]["macroBindings"], json!({}));
    let next = apply_patch(
      &cur,
      json!({ "shortcuts": { "macroBindings": { "m1": "Ctrl+Shift+1" } } }),
    )
    .unwrap();
    assert_eq!(next.shortcuts.macro_bindings["m1"], "Ctrl+Shift+1");
    // Repetido com uma ação fixa: recusado pelo update.
    assert!(
      apply_patch(
        &next,
        json!({ "shortcuts": { "bindings": { "home": "Ctrl+Shift+1" } } })
      )
      .is_err()
    );
    // Excluir a macro e o atalho dela num patch só (como a interface faz).
    let removed = apply_patch(
      &next,
      json!({ "macros": { "items": [] }, "shortcuts": { "macroBindings": { "m1": null } } }),
    )
    .unwrap();
    assert!(removed.shortcuts.macro_bindings.is_empty());
    // Arquivo antigo, sem o campo: vazio.
    let old: ShortcutsSettings = serde_json::from_value(json!({ "enabled": true })).unwrap();
    assert!(old.macro_bindings.is_empty());
  }
}
