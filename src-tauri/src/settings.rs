//! Configurações do app: fonte única da verdade, persistida em `settings.json`
//! na pasta de dados do app e exposta ao frontend pelos comandos
//! `get_settings` / `update_settings` (evento `settings-changed`).
//!
//! # Como adicionar a configuração de uma funcionalidade
//!
//! 1. No módulo da funcionalidade (ex.: `src/sleep_timer.rs`), defina uma
//!    sub-struct com `Default` (manual, se os padrões não forem zero/false):
//!
//!    ```ignore
//!    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
//!    #[serde(rename_all = "camelCase", default)]
//!    pub struct SleepTimerSettings {
//!      pub enabled: bool,
//!      pub minutes: u32,
//!    }
//!    impl Default for SleepTimerSettings { /* ... */ }
//!    ```
//!
//! 2. Adicione UMA linha em [`Settings`], no lugar reservado (ordem
//!    alfabética, separado por linha em branco): `pub sleep_timer: SleepTimerSettings,`.
//!    `#[serde(default)]` garante que `settings.json` antigos continuem válidos.
//! 3. Se houver regras (faixas de valores etc.), uma linha em
//!    [`Settings::validate`] chamando a validação do seu módulo.
//! 4. Para reagir a mudanças (iniciar/cancelar tarefas, registrar atalhos...),
//!    uma linha em [`on_settings_changed`] chamando o seu módulo.
//!
//! Para ler as configurações fora de um comando:
//! `app.state::<SettingsState>().get()` (precisa de `tauri::Manager`).
//!
//! No frontend, estenda a interface `Settings` em `src/lib/settings.svelte.ts`.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::i18n::{Lang, Msg, TrResult};
use crate::storage;

const FILE_NAME: &str = "settings.json";

/// Evento emitido (com as novas [`Settings`]) sempre que algo muda.
pub const SETTINGS_CHANGED_EVENT: &str = "settings-changed";

/// Preferência de idioma da interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanguagePref {
  /// Segue o idioma do sistema (português → pt-BR; qualquer outro → inglês).
  #[default]
  #[serde(rename = "auto")]
  Auto,
  #[serde(rename = "pt-BR")]
  PtBr,
  #[serde(rename = "en")]
  En,
}

/// Tema da interface (#18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
  /// Segue o tema claro/escuro do sistema operacional.
  #[default]
  System,
  Dark,
  Light,
}

impl ThemePref {
  /// Tema nativo da janela (barra de título); `None` segue o sistema.
  pub fn window_theme(self) -> Option<tauri::Theme> {
    match self {
      ThemePref::System => None,
      ThemePref::Dark => Some(tauri::Theme::Dark),
      ThemePref::Light => Some(tauri::Theme::Light),
    }
  }
}

/// Todas as configurações. Cada funcionalidade tem UM campo próprio (uma
/// sub-struct definida no seu módulo), em ordem alfabética e separado dos
/// vizinhos por linha em branco, para branches paralelas não colidirem.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
  // [autostart] iniciar com o Windows.
  pub autostart: crate::autostart::AutostartSettings,

  // [devices] apelidos, ordem e dispositivos ocultos.
  pub devices: crate::devices::DevicesSettings,

  // [diagnostics] logs detalhados.
  pub diagnostics: crate::diagnostics::DiagnosticsSettings,

  // [history] histórico de uso.
  pub history: crate::history::HistorySettings,

  /// Idioma da interface: "auto" | "pt-BR" | "en".
  pub language: LanguagePref,

  // [integrations] API local + MQTT (automação residencial).
  pub local_api: crate::integrations::LocalApiSettings,
  pub mqtt: crate::integrations::MqttSettings,

  // [macros] macros de teclas.
  pub macros: crate::macros::MacrosSettings,
  // [notifications] notificações do Windows.
  pub notifications: crate::notifications::NotificationsSettings,

  pub onboarding: crate::onboarding::OnboardingSettings, // [onboarding]
  /// [parental] limites de tempo por app.
  pub parental: crate::parental::ParentalSettings,

  // [realtime] eventos em tempo real via ECP-2 (experimental).
  pub realtime: crate::ecp2::RealtimeSettings,

  // [schedules] agendamentos.
  pub schedules: crate::schedules::ScheduleSettings,

  // [shortcuts] atalhos globais.
  pub shortcuts: crate::shortcuts::ShortcutsSettings,
  /// [sleepTimer] timer de desligamento.
  pub sleep_timer: crate::sleep_timer::SleepTimerSettings,

  /// [theme] Tema da interface: "system" | "dark" | "light".
  pub theme: ThemePref,

  /// [updater] atualização automática.
  pub updater: crate::updater::UpdaterSettings,
}

impl Settings {
  /// Regras que o tipo sozinho não garante. Chamado antes de salvar.
  pub fn validate(&self) -> Result<(), Msg> {
    // `language` e `theme` já são validados pelo serde (enums).

    self.autostart.validate()?; // [autostart]

    self.devices.validate()?; // [devices]
    self.history.validate()?; // [history]

    self.local_api.validate()?; // [integrations]
    self.mqtt.validate()?; // [integrations]

    self.macros.validate()?; // [macros]
    // [notifications]: só booleanos, nada a validar além do serde.

    self.parental.validate()?; // [parental]

    self.schedules.validate()?; // [schedules]

    self.shortcuts.validate(&self.macros)?; // [shortcuts] (atalhos de macros conferidos com as macros)

    self.sleep_timer.validate()?; // [sleepTimer]

    // [updater]: self.updater.validate()?;

    Ok(())
  }

  /// Garante ids não vazios e únicos nas listas editadas pela interface
  /// (regras de controle parental, agendamentos e macros). `settings.json`
  /// antigos ou editados à mão podem ter itens sem `id`, o que quebraria as
  /// listas da interface e faria toda alteração ser recusada pela validação.
  /// O primeiro item com um id o mantém; os demais (vazios ou repetidos)
  /// ganham um id novo. Retorna se algo mudou.
  pub fn normalize_ids(&mut self) -> bool {
    let parental = fill_ids(
      self.parental.rules.iter_mut().map(|r| &mut r.id),
      "parental-",
    );
    let schedules = fill_ids(
      self.schedules.rules.iter_mut().map(|r| &mut r.id),
      "schedule-",
    );
    let macros = fill_ids(self.macros.items.iter_mut().map(|m| &mut m.id), "macro-");
    parental || schedules || macros
  }

  /// Idioma efetivo: o escolhido, ou o do sistema quando "auto".
  pub fn lang(&self) -> Lang {
    match self.language {
      LanguagePref::Auto => system_lang(),
      LanguagePref::PtBr => Lang::PtBr,
      LanguagePref::En => Lang::En,
    }
  }
}

/// Idioma do sistema operacional, já normalizado para um idioma suportado.
pub fn system_lang() -> Lang {
  sys_locale::get_locale()
    .map(|l| Lang::from_code(&l))
    .unwrap_or(Lang::En)
}

/// Troca ids vazios ou repetidos por `<prefixo><n>` ainda não usados.
fn fill_ids<'a>(ids: impl Iterator<Item = &'a mut String>, prefix: &str) -> bool {
  let mut ids: Vec<&mut String> = ids.collect();
  let taken: std::collections::HashSet<String> = ids
    .iter()
    .filter(|id| !id.is_empty())
    .map(|id| id.to_string())
    .collect();
  let mut seen = std::collections::HashSet::new();
  let mut next = 0u32;
  let mut changed = false;
  for id in ids.iter_mut() {
    if !id.is_empty() && seen.insert(id.to_string()) {
      continue;
    }
    let fresh = loop {
      next += 1;
      let candidate = format!("{prefix}{next}");
      if !taken.contains(&candidate) && !seen.contains(&candidate) {
        break candidate;
      }
    };
    seen.insert(fresh.clone());
    **id = fresh;
    changed = true;
  }
  changed
}

/// Mescla `patch` em `base` (JSON Merge Patch, RFC 7396): objetos são
/// mesclados recursivamente, outros valores substituem e `null` remove a
/// chave (que volta ao padrão na desserialização).
pub fn merge_patch(base: &mut Value, patch: Value) {
  match patch {
    Value::Object(patch) => {
      if !base.is_object() {
        *base = Value::Object(Default::default());
      }
      let Value::Object(map) = base else {
        unreachable!()
      };
      for (k, v) in patch {
        if v.is_null() {
          map.remove(&k);
        } else {
          merge_patch(map.entry(k).or_insert(Value::Null), v);
        }
      }
    }
    other => *base = other,
  }
}

/// Aplica um patch JSON a `current`, devolvendo as novas configurações já
/// validadas. Não toca em disco (testável).
pub fn apply_patch(current: &Settings, patch: Value) -> Result<Settings, Msg> {
  if !patch.is_object() {
    return Err(Msg::SettingsInvalid("patch must be a JSON object".into()));
  }
  let mut value = serde_json::to_value(current).map_err(|e| Msg::SettingsInvalid(e.to_string()))?;
  merge_patch(&mut value, patch);
  let next: Settings =
    serde_json::from_value(value).map_err(|e| Msg::SettingsInvalid(e.to_string()))?;
  next.validate()?;
  Ok(next)
}

/// Estado gerenciado pelo Tauri (carregado no `setup`).
pub struct SettingsState(pub Mutex<Settings>);

impl SettingsState {
  pub fn load(app: &AppHandle) -> Self {
    Self(Mutex::new(load(app)))
  }

  /// Cópia das configurações atuais.
  pub fn get(&self) -> Settings {
    self.0.lock().map(|s| s.clone()).unwrap_or_default()
  }

  /// Idioma efetivo atual (para traduzir mensagens dos comandos).
  pub fn lang(&self) -> Lang {
    self
      .0
      .lock()
      .map(|s| s.lang())
      .unwrap_or_else(|_| system_lang())
  }
}

fn load(app: &AppHandle) -> Settings {
  let Ok(path) = storage::data_file(app, FILE_NAME) else {
    return Settings::default();
  };
  let Ok(text) = std::fs::read_to_string(&path) else {
    return Settings::default();
  };
  parse(&text)
}

/// Lê `settings.json`. Campos desconhecidos são ignorados e faltantes usam o
/// padrão; um arquivo inválido vira as configurações padrão. Ids faltantes ou
/// repetidos são corrigidos ([`Settings::normalize_ids`]).
fn parse(text: &str) -> Settings {
  let mut settings: Settings = serde_json::from_str(text).unwrap_or_else(|e| {
    log::warn!("settings.json inválido, usando o padrão: {e}");
    Settings::default()
  });
  if settings.normalize_ids() {
    log::warn!("settings.json: itens sem id ou com id repetido receberam um id novo");
  }
  settings
}

fn save(app: &AppHandle, settings: &Settings) -> Result<(), Msg> {
  let path = storage::data_file(app, FILE_NAME)?;
  let json =
    serde_json::to_string_pretty(settings).map_err(|e| Msg::SettingsSaveFailed(e.to_string()))?;
  storage::write_atomic(&path, &json).map_err(|e| e.into_msg(Msg::SettingsSaveFailed))
}

/// Ponto único para reagir a mudanças de configuração. Chamado depois de
/// salvar, fora do lock (pode ler `SettingsState` à vontade).
pub fn on_settings_changed(app: &AppHandle, old: &Settings, new: &Settings) {
  if old.lang() != new.lang() {
    crate::tray::refresh_menu(app, new.lang());
  }

  if old.theme != new.theme {
    apply_window_theme(app, new.theme); // [theme]
  }

  crate::autostart::on_settings_changed(app, &old.autostart, &new.autostart); // [autostart]

  crate::diagnostics::on_settings_changed(app, &old.diagnostics, &new.diagnostics); // [diagnostics]

  crate::history::on_settings_changed(app, &old.history, &new.history); // [history]

  crate::integrations::on_settings_changed(app, old, new); // [integrations]

  crate::macros::on_settings_changed(app, &old.macros, &new.macros); // [macros]
  crate::notifications::on_settings_changed(app, &old.notifications, &new.notifications); // [notifications]

  crate::parental::on_settings_changed(app, &old.parental, &new.parental); // [parental]

  crate::ecp2::on_settings_changed(app, &old.realtime, &new.realtime); // [realtime]

  crate::schedules::on_settings_changed(app, &old.schedules, &new.schedules); // [schedules]

  crate::shortcuts::on_settings_changed(app, old, new); // [shortcuts] (também reage às macros)

  crate::sleep_timer::on_settings_changed(app, &old.sleep_timer, &new.sleep_timer); // [sleepTimer]

  // [updater]: crate::updater::on_settings_changed(app, &old.updater, &new.updater);
}

/// [theme] Aplica o tema à barra de título nativa da janela principal (a
/// interface em si é tematizada pelo frontend, via `data-theme`).
pub fn apply_window_theme(app: &AppHandle, theme: ThemePref) {
  if let Some(window) = app.get_webview_window("main")
    && let Err(e) = window.set_theme(theme.window_theme())
  {
    log::warn!("falha ao aplicar o tema da janela: {e}");
  }
}

#[tauri::command]
pub fn get_settings(state: State<'_, SettingsState>) -> Settings {
  state.get()
}

/// Mescla `patch` nas configurações atuais, valida, salva, emite
/// `settings-changed` e chama [`on_settings_changed`].
#[tauri::command]
pub fn update_settings(
  app: AppHandle,
  state: State<'_, SettingsState>,
  patch: Value,
) -> Result<Settings, String> {
  let lang = state.lang();
  let (old, new) = {
    let mut guard = state
      .0
      .lock()
      .map_err(|_| Msg::SettingsUnavailable.tr(lang))?;
    let next = apply_patch(&guard, patch).tr_err(lang)?;
    if next == *guard {
      return Ok(next);
    }
    save(&app, &next).tr_err(next.lang())?;
    let old = std::mem::replace(&mut *guard, next.clone());
    (old, next)
  };
  if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, &new) {
    log::warn!("falha ao emitir {SETTINGS_CHANGED_EVENT}: {e}");
  }
  on_settings_changed(&app, &old, &new);
  Ok(new)
}

/// Idioma do sistema normalizado: "pt-BR" ou "en".
#[tauri::command]
pub fn get_system_language() -> String {
  system_lang().code().to_string()
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn defaults_and_backward_compatibility() {
    assert_eq!(Settings::default().language, LanguagePref::Auto);
    // Arquivo vazio, campos faltando ou desconhecidos (de outra versão): padrão.
    assert_eq!(parse("{}"), Settings::default());
    assert_eq!(
      parse(r#"{"futureFeature":{"enabled":true}}"#),
      Settings::default()
    );
    assert_eq!(parse(r#"{"language":"en"}"#).language, LanguagePref::En);
    // JSON quebrado não derruba o app.
    assert_eq!(parse("{not json"), Settings::default());
  }

  #[test]
  fn assigns_missing_and_duplicate_ids_on_load() {
    let s = parse(
      r#"{
        "parental": { "rules": [
          { "appId": "12", "dailyMinutes": 30 },
          { "id": "a", "appId": "13", "dailyMinutes": 30 },
          { "appId": "14", "dailyMinutes": 30 }
        ] },
        "schedules": { "rules": [
          { "id": "x", "time": "07:00" },
          { "id": "x", "time": "08:00" },
          { "id": "schedule-1", "time": "09:00" }
        ] },
        "macros": { "items": [ { "name": "Sem id", "steps": [] } ] }
      }"#,
    );
    let parental: Vec<&str> = s.parental.rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(parental, ["parental-1", "a", "parental-2"]);
    let schedules: Vec<&str> = s.schedules.rules.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(schedules, ["x", "schedule-2", "schedule-1"]);
    assert_eq!(s.macros.items[0].id, "macro-1");
    assert!(s.parental.validate().is_ok());
    assert!(s.schedules.validate().is_ok());
    // Já normalizado: nada muda.
    let mut again = s.clone();
    assert!(!again.normalize_ids());
    assert_eq!(again, s);
  }

  #[test]
  fn json_is_camel_case_with_language_codes() {
    let s = apply_patch(&Settings::default(), json!({ "language": "pt-BR" })).unwrap();
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["language"], json!("pt-BR"));
  }

  #[test]
  fn merge_patch_rfc7396() {
    let mut base = json!({ "a": 1, "b": { "c": 2, "d": 3 } });
    merge_patch(&mut base, json!({ "b": { "c": 9, "d": null }, "e": [1] }));
    assert_eq!(base, json!({ "a": 1, "b": { "c": 9 }, "e": [1] }));
    merge_patch(&mut base, json!({ "b": 5 }));
    assert_eq!(base["b"], json!(5));
  }

  #[test]
  fn apply_patch_validates() {
    let cur = Settings::default();
    let next = apply_patch(&cur, json!({ "language": "en" })).unwrap();
    assert_eq!(next.language, LanguagePref::En);
    assert_eq!(next.lang(), Lang::En);
    // null volta ao padrão.
    let reset = apply_patch(&next, json!({ "language": null })).unwrap();
    assert_eq!(reset.language, LanguagePref::Auto);
    // Valor desconhecido e patch que não é objeto são recusados.
    assert!(matches!(
      apply_patch(&cur, json!({ "language": "es" })),
      Err(Msg::SettingsInvalid(_))
    ));
    assert!(apply_patch(&cur, json!("en")).is_err());
    // [theme] padrão "system"; só "system" | "dark" | "light".
    assert_eq!(cur.theme, ThemePref::System);
    let light = apply_patch(&cur, json!({ "theme": "light" })).unwrap();
    assert_eq!(light.theme, ThemePref::Light);
    assert_eq!(
      serde_json::to_value(&light).unwrap()["theme"],
      json!("light")
    );
    assert_eq!(light.theme.window_theme(), Some(tauri::Theme::Light));
    assert_eq!(ThemePref::System.window_theme(), None);
    assert!(apply_patch(&cur, json!({ "theme": "Light" })).is_err());
    assert!(apply_patch(&cur, json!({ "theme": "sepia" })).is_err());
    // Chaves desconhecidas são ignoradas.
    assert_eq!(apply_patch(&cur, json!({ "nope": 1 })).unwrap(), cur);
  }
}
