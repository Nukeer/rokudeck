//! [devices] Apelidos, ordem personalizada e dispositivos ocultos (#12).
//!
//! Configurações em `settings.devices`:
//! `{ aliases: { [serial]: string }, order: [serial...], hidden: [serial...] }`.
//!
//! - Apelido: até [`MAX_ALIAS_CHARS`] caracteres, sem caracteres de controle;
//!   espaços nas pontas são removidos e apelido vazio equivale a "sem apelido"
//!   (normalizado na desserialização).
//! - Ordem: lista de seriais; seriais desconhecidos são ignorados e dispositivos
//!   novos vão para o fim ([`merge_order`], igual ao `mergeOrder` do frontend).
//! - Ocultos: afetam só a lista e os seletores da interface. Agendamentos,
//!   notificações, controle parental etc. continuam valendo para eles.
//!
//! Nome exibido: [`display_name`] é a fonte única no backend para textos com o
//! nome do dispositivo (notificações, payloads `deviceName`, mensagens de erro).
//!
//! Comando: `forget_device({ serial })` remove o dispositivo de
//! `known_devices.json` e apaga apelido/ordem/oculto dele.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};

use crate::i18n::{Msg, TrResult};
use crate::known::{KnownDevice, KnownDevices};
use crate::settings::{Settings, SettingsState};

/// Tamanho máximo do apelido (em caracteres).
pub const MAX_ALIAS_CHARS: usize = 40;
/// Tamanho máximo de um serial guardado nas listas.
const MAX_SERIAL_CHARS: usize = 64;
/// Limite de entradas em cada lista/mapa (proteção contra arquivos absurdos).
const MAX_ENTRIES: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DevicesSettings {
  /// serial -> apelido (já normalizado).
  #[serde(deserialize_with = "de_aliases")]
  pub aliases: BTreeMap<String, String>,
  /// Ordem personalizada (seriais).
  #[serde(deserialize_with = "de_serials")]
  pub order: Vec<String>,
  /// Seriais ocultos na interface.
  #[serde(deserialize_with = "de_serials")]
  pub hidden: Vec<String>,
}

/// Normaliza um apelido: remove espaços nas pontas; vazio vira `None`.
pub fn normalize_alias(alias: &str) -> Option<String> {
  let a = alias.trim();
  (!a.is_empty()).then(|| a.to_string())
}

fn valid_text(s: &str, max: usize) -> bool {
  s.chars().count() <= max && !s.chars().any(char::is_control)
}

fn de_aliases<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, String>, D::Error> {
  let raw = BTreeMap::<String, String>::deserialize(d)?;
  Ok(
    raw
      .into_iter()
      .filter_map(|(serial, alias)| {
        let serial = serial.trim().to_string();
        let alias = normalize_alias(&alias)?;
        (!serial.is_empty()).then_some((serial, alias))
      })
      .collect(),
  )
}

/// Remove vazios e repetidos, mantendo a primeira ocorrência.
fn de_serials<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
  let raw = Vec::<String>::deserialize(d)?;
  let mut seen = HashSet::new();
  Ok(
    raw
      .into_iter()
      .map(|s| s.trim().to_string())
      .filter(|s| !s.is_empty() && seen.insert(s.clone()))
      .collect(),
  )
}

impl DevicesSettings {
  pub fn validate(&self) -> Result<(), Msg> {
    if self.aliases.len() > MAX_ENTRIES
      || self.order.len() > MAX_ENTRIES
      || self.hidden.len() > MAX_ENTRIES
    {
      return Err(Msg::DevicesTooMany(MAX_ENTRIES));
    }
    let serials = self.aliases.keys().chain(&self.order).chain(&self.hidden);
    for serial in serials {
      if !valid_text(serial, MAX_SERIAL_CHARS) {
        return Err(Msg::DevicesInvalidSerial);
      }
    }
    for alias in self.aliases.values() {
      if !valid_text(alias, MAX_ALIAS_CHARS) {
        return Err(Msg::DeviceAliasInvalid(MAX_ALIAS_CHARS));
      }
    }
    Ok(())
  }

  /// Apelido do dispositivo ou `fallback` (o nome informado pela própria TV).
  pub fn name_for(&self, serial: &str, fallback: &str) -> String {
    self
      .aliases
      .get(serial)
      .cloned()
      .unwrap_or_else(|| fallback.to_string())
  }
}

/// Nome exibido do dispositivo: o apelido, se houver, ou `fallback`.
pub fn display_name(app: &AppHandle, serial: &str, fallback: &str) -> String {
  let state = app.state::<SettingsState>();
  match state.0.lock() {
    Ok(s) => s.devices.name_for(serial, fallback),
    Err(_) => fallback.to_string(),
  }
}

/// Cópia de `device` com `name` trocado pelo nome exibido.
pub fn aliased(app: &AppHandle, mut device: KnownDevice) -> KnownDevice {
  device.name = display_name(app, &device.serial, &device.name);
  device
}

/// Ordem efetiva: as entradas de `order` presentes em `serials` (na ordem
/// salva) seguidas dos seriais novos (na ordem em que aparecem em `serials`).
pub fn merge_order(order: &[String], serials: &[String]) -> Vec<String> {
  let present: HashSet<&str> = serials.iter().map(String::as_str).collect();
  let mut seen = HashSet::new();
  let mut out: Vec<String> = order
    .iter()
    .filter(|s| present.contains(s.as_str()) && seen.insert(s.as_str()))
    .cloned()
    .collect();
  for s in serials {
    if seen.insert(s.as_str()) {
      out.push(s.clone());
    }
  }
  out
}

/// Patch (JSON Merge Patch) que apaga todos os rastros de `serial`.
/// `remaining`: seriais conhecidos que continuam (para podar a ordem).
pub fn forget_patch(cfg: &DevicesSettings, serial: &str, remaining: &[String]) -> Value {
  let remaining: Vec<String> = remaining
    .iter()
    .filter(|s| s.as_str() != serial)
    .cloned()
    .collect();
  let order: Vec<String> = merge_order(&cfg.order, &remaining)
    .into_iter()
    .filter(|s| cfg.order.contains(s))
    .collect();
  let hidden: Vec<&String> = cfg.hidden.iter().filter(|s| *s != serial).collect();
  json!({ "devices": { "aliases": { serial: null }, "order": order, "hidden": hidden } })
}

/// Remove o dispositivo de `known_devices.json` e as configurações dele.
/// Se ele ainda estiver na rede, volta a ser lembrado na próxima descoberta.
#[tauri::command]
pub fn forget_device(
  app: AppHandle,
  known: State<'_, KnownDevices>,
  settings: State<'_, SettingsState>,
  serial: String,
) -> Result<Settings, String> {
  let lang = settings.lang();
  known.remove(&app, &serial).tr_err(lang)?;
  let remaining: Vec<String> = known
    .list(&app)
    .tr_err(lang)?
    .into_iter()
    .map(|d| d.serial)
    .collect();
  let patch = forget_patch(&settings.get().devices, &serial, &remaining);
  log::info!("dispositivo esquecido: {serial}");
  crate::settings::update_settings(app, settings, patch)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::settings::apply_patch;

  fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
  }

  #[test]
  fn defaults_are_empty() {
    let d = Settings::default().devices;
    assert!(d.aliases.is_empty() && d.order.is_empty() && d.hidden.is_empty());
    let v = serde_json::to_value(Settings::default()).unwrap();
    assert_eq!(
      v["devices"],
      json!({ "aliases": {}, "order": [], "hidden": [] })
    );
  }

  #[test]
  fn alias_is_trimmed_and_empty_removes() {
    let cur = Settings::default();
    let next = apply_patch(
      &cur,
      json!({ "devices": { "aliases": { "S1": "  Sala  ", "S2": "   ", " S3 ": "Quarto" } } }),
    )
    .unwrap();
    assert_eq!(next.devices.aliases.get("S1").unwrap(), "Sala");
    assert!(!next.devices.aliases.contains_key("S2"));
    assert_eq!(next.devices.aliases.get("S3").unwrap(), "Quarto");
    // null remove (merge patch) e "" também.
    let next = apply_patch(
      &next,
      json!({ "devices": { "aliases": { "S1": null, "S3": "" } } }),
    )
    .unwrap();
    assert!(next.devices.aliases.is_empty());
    assert_eq!(normalize_alias("  a b "), Some("a b".into()));
    assert_eq!(normalize_alias(" \t "), None);
  }

  #[test]
  fn alias_validation() {
    let cur = Settings::default();
    let max = "á".repeat(MAX_ALIAS_CHARS);
    assert!(apply_patch(&cur, json!({ "devices": { "aliases": { "S1": max } } })).is_ok());
    let long = "a".repeat(MAX_ALIAS_CHARS + 1);
    assert!(matches!(
      apply_patch(&cur, json!({ "devices": { "aliases": { "S1": long } } })),
      Err(Msg::DeviceAliasInvalid(_))
    ));
    assert!(matches!(
      apply_patch(
        &cur,
        json!({ "devices": { "aliases": { "S1": "TV\nSala" } } })
      ),
      Err(Msg::DeviceAliasInvalid(_))
    ));
    assert!(matches!(
      apply_patch(&cur, json!({ "devices": { "hidden": ["S\u{7}"] } })),
      Err(Msg::DevicesInvalidSerial)
    ));
    let many: Vec<String> = (0..=MAX_ENTRIES).map(|i| format!("S{i}")).collect();
    assert!(matches!(
      apply_patch(&cur, json!({ "devices": { "order": many } })),
      Err(Msg::DevicesTooMany(_))
    ));
  }

  #[test]
  fn lists_are_deduplicated() {
    let next = apply_patch(
      &Settings::default(),
      json!({ "devices": { "order": ["A", "B", "A", " ", "C"], "hidden": ["B", "B"] } }),
    )
    .unwrap();
    assert_eq!(next.devices.order, s(&["A", "B", "C"]));
    assert_eq!(next.devices.hidden, s(&["B"]));
  }

  #[test]
  fn display_name_falls_back() {
    let mut d = DevicesSettings::default();
    assert_eq!(d.name_for("S1", "Roku TV"), "Roku TV");
    d.aliases.insert("S1".into(), "Sala".into());
    assert_eq!(d.name_for("S1", "Roku TV"), "Sala");
    assert_eq!(d.name_for("S2", "Quarto"), "Quarto");
  }

  #[test]
  fn order_merge_drops_unknown_and_appends_new() {
    assert_eq!(
      merge_order(&s(&["C", "X", "A"]), &s(&["A", "B", "C", "D"])),
      s(&["C", "A", "B", "D"])
    );
    assert_eq!(merge_order(&[], &s(&["B", "A"])), s(&["B", "A"]));
    assert_eq!(merge_order(&s(&["A", "A"]), &s(&["A"])), s(&["A"]));
    assert!(merge_order(&s(&["A"]), &[]).is_empty());
  }

  #[test]
  fn forget_removes_all_traces() {
    let cur = apply_patch(
      &Settings::default(),
      json!({ "devices": {
        "aliases": { "S1": "Sala", "S2": "Quarto" },
        "order": ["S2", "S1", "GONE"],
        "hidden": ["S1", "S3"],
      } }),
    )
    .unwrap();
    let patch = forget_patch(&cur.devices, "S1", &s(&["S2", "S3"]));
    let next = apply_patch(&cur, patch).unwrap();
    assert_eq!(next.devices.aliases.len(), 1);
    assert!(!next.devices.aliases.contains_key("S1"));
    assert_eq!(next.devices.order, s(&["S2"]));
    assert_eq!(next.devices.hidden, s(&["S3"]));
    // Nada a apagar: continua válido.
    let again = apply_patch(&next, forget_patch(&next.devices, "S1", &s(&["S2"]))).unwrap();
    assert_eq!(again.devices, next.devices);
  }
}
