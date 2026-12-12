//! Dispositivos já vistos, persistidos em `known_devices.json` na pasta de
//! dados do app. Usado para Wake-on-LAN (MACs + último IP).

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::ecp::RokuDevice;

const FILE_NAME: &str = "known_devices.json";
/// Sem mudanças, o `lastSeen` só é regravado em disco após este intervalo.
const TOUCH_INTERVAL_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KnownDevice {
  pub serial: String,
  pub name: String,
  pub model: String,
  pub is_tv: bool,
  pub last_ip: String,
  #[serde(default)]
  pub macs: Vec<String>,
  /// Segundos desde a época Unix.
  pub last_seen: u64,
}

/// Estado gerenciado pelo Tauri; carregado do disco na primeira utilização.
#[derive(Default)]
pub struct KnownDevices(Mutex<Option<Vec<KnownDevice>>>);

pub fn now_secs() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs())
    .unwrap_or(0)
}

fn file_path(app: &AppHandle) -> Result<PathBuf, String> {
  app
    .path()
    .app_data_dir()
    .map(|d| d.join(FILE_NAME))
    .map_err(|e| format!("Pasta de dados do app indisponível: {e}"))
}

fn load(app: &AppHandle) -> Vec<KnownDevice> {
  let Ok(path) = file_path(app) else {
    return Vec::new();
  };
  match std::fs::read_to_string(&path) {
    Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
      log::warn!("known_devices.json inválido, ignorando: {e}");
      Vec::new()
    }),
    Err(_) => Vec::new(),
  }
}

fn save(app: &AppHandle, list: &[KnownDevice]) -> Result<(), String> {
  let path = file_path(app)?;
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir).map_err(|e| format!("Falha ao criar a pasta de dados: {e}"))?;
  }
  let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
  // Grava num arquivo temporário e renomeia, para não corromper em caso de queda.
  let tmp = path.with_extension("json.tmp");
  std::fs::write(&tmp, json)
    .map_err(|e| format!("Falha ao salvar dispositivos conhecidos: {e}"))?;
  std::fs::rename(&tmp, &path).map_err(|e| format!("Falha ao salvar dispositivos conhecidos: {e}"))
}

/// Mescla `d` na lista. Retorna `true` se algo relevante mudou (exceto um
/// `lastSeen` recente), indicando que vale gravar em disco.
pub fn merge(list: &mut Vec<KnownDevice>, d: &RokuDevice, now: u64) -> bool {
  // Sem device-info (ex.: modo limitado) o modelo vem vazio e o nome é genérico:
  // nesse caso só atualizamos IP e data, sem apagar o que já sabíamos.
  let partial = d.model.is_empty();
  match list.iter_mut().find(|k| k.serial == d.serial) {
    Some(k) => {
      let before = k.clone();
      k.last_ip = d.ip.clone();
      if !partial {
        k.name = d.name.clone();
        k.model = d.model.clone();
        k.is_tv = d.is_tv;
      }
      if !d.macs.is_empty() {
        k.macs = d.macs.clone();
      }
      let stale = now.saturating_sub(before.last_seen) >= TOUCH_INTERVAL_SECS;
      k.last_seen = now;
      let mut cmp = before;
      cmp.last_seen = now;
      *k != cmp || stale
    }
    None => {
      list.push(KnownDevice {
        serial: d.serial.clone(),
        name: d.name.clone(),
        model: d.model.clone(),
        is_tv: d.is_tv,
        last_ip: d.ip.clone(),
        macs: d.macs.clone(),
        last_seen: now,
      });
      true
    }
  }
}

impl KnownDevices {
  fn with<R>(
    &self,
    app: &AppHandle,
    f: impl FnOnce(&mut Vec<KnownDevice>) -> R,
  ) -> Result<R, String> {
    let mut guard = self
      .0
      .lock()
      .map_err(|_| "Lista de dispositivos conhecidos indisponível")?;
    let list = guard.get_or_insert_with(|| load(app));
    Ok(f(list))
  }

  /// Registra os dispositivos vistos agora e grava em disco se necessário.
  pub fn upsert(&self, app: &AppHandle, devices: &[RokuDevice]) -> Result<(), String> {
    if devices.is_empty() {
      return Ok(());
    }
    let now = now_secs();
    self.with(app, |list| {
      let mut changed = false;
      for d in devices {
        changed |= merge(list, d, now);
      }
      if changed { save(app, list) } else { Ok(()) }
    })?
  }

  /// Lista ordenada do visto mais recentemente para o mais antigo.
  pub fn list(&self, app: &AppHandle) -> Result<Vec<KnownDevice>, String> {
    let mut out = self.with(app, |list| list.clone())?;
    out.sort_by(|a, b| {
      b.last_seen
        .cmp(&a.last_seen)
        .then_with(|| a.name.cmp(&b.name))
    });
    Ok(out)
  }

  pub fn get(&self, app: &AppHandle, serial: &str) -> Result<Option<KnownDevice>, String> {
    self.with(app, |list| {
      list.iter().find(|k| k.serial == serial).cloned()
    })
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn dev(serial: &str, ip: &str, model: &str, macs: &[&str]) -> RokuDevice {
    RokuDevice {
      ip: ip.into(),
      serial: serial.into(),
      name: if model.is_empty() {
        format!("Roku ({ip})")
      } else {
        "TV da Sala".into()
      },
      model: model.into(),
      is_tv: true,
      power_mode: String::new(),
      macs: macs.iter().map(|m| m.to_string()).collect(),
    }
  }

  #[test]
  fn merge_inserts_updates_and_keeps_known_data() {
    let mut list = Vec::new();
    assert!(merge(
      &mut list,
      &dev("S1", "192.168.1.3", "50U6125", &["84:c8:a0:00:11:22"]),
      1000
    ));
    assert_eq!(list.len(), 1);

    // Mesma informação logo depois: não precisa gravar.
    assert!(!merge(
      &mut list,
      &dev("S1", "192.168.1.3", "50U6125", &["84:c8:a0:00:11:22"]),
      1010
    ));
    assert_eq!(list[0].last_seen, 1010);

    // Visto parcialmente (modo limitado) em outro IP: mantém nome/modelo/MACs.
    assert!(merge(&mut list, &dev("S1", "192.168.1.9", "", &[]), 1020));
    let k = &list[0];
    assert_eq!(k.last_ip, "192.168.1.9");
    assert_eq!(k.name, "TV da Sala");
    assert_eq!(k.model, "50U6125");
    assert_eq!(k.macs, vec!["84:c8:a0:00:11:22".to_string()]);

    // Sem mudanças mas após o intervalo: regrava para atualizar lastSeen.
    assert!(merge(
      &mut list,
      &dev("S1", "192.168.1.9", "", &[]),
      1020 + TOUCH_INTERVAL_SECS
    ));
  }

  #[test]
  fn json_is_camel_case() {
    let k = KnownDevice {
      serial: "S1".into(),
      name: "TV".into(),
      model: "M".into(),
      is_tv: true,
      last_ip: "192.168.1.3".into(),
      macs: vec!["84:c8:a0:00:11:22".into()],
      last_seen: 5,
    };
    let json = serde_json::to_string(&k).unwrap();
    assert!(
      json.contains("\"isTv\":true")
        && json.contains("\"lastIp\"")
        && json.contains("\"lastSeen\":5")
    );
    assert_eq!(serde_json::from_str::<KnownDevice>(&json).unwrap(), k);
  }
}
