//! Atualização automática pelo GitHub Releases (`tauri-plugin-updater`).
//!
//! O endpoint (`latest.json` do último release **publicado**), a chave pública
//! e o modo de instalação do NSIS ficam em `tauri.conf.json` (`plugins.updater`).
//!
//! - `check_for_update`: consulta o endpoint; `None` quando já está na última
//!   versão ou quando ainda não existe release com `latest.json` (404).
//! - `install_update`: baixa (evento `update-progress`), verifica a assinatura,
//!   instala e reinicia o app. No Windows o instalador NSIS (modo passivo)
//!   fecha o app e o abre de novo ao terminar.
//! - Na inicialização, se `updater.checkOnStartup`, verifica em segundo plano
//!   (~10 s depois) e emite `update-available`; falhas só vão para o log.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Error as UpdaterError, Update, UpdaterExt};

use crate::i18n::{Msg, TrResult};
use crate::settings::SettingsState;

/// Evento emitido (com [`UpdateInfo`]) quando a verificação da inicialização acha uma versão nova.
pub const UPDATE_AVAILABLE_EVENT: &str = "update-available";
/// Evento emitido (com [`Progress`]) durante o download.
pub const UPDATE_PROGRESS_EVENT: &str = "update-progress";

/// Espera antes da verificação automática, para não disputar rede/CPU com a abertura do app.
const STARTUP_DELAY: Duration = Duration::from_secs(10);
/// Tempo máximo de cada requisição ao endpoint.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

/// Configurações da atualização (campo `updater` de `settings.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdaterSettings {
  /// Verificar atualizações ao abrir o app.
  pub check_on_startup: bool,
  /// Última verificação concluída (segundos Unix).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub last_check: Option<u64>,
}

impl Default for UpdaterSettings {
  fn default() -> Self {
    Self {
      check_on_startup: true,
      last_check: None,
    }
  }
}

/// Versão disponível, como o frontend a recebe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
  pub version: String,
  pub current_version: String,
  /// Data de publicação (RFC 3339), se o `latest.json` tiver.
  pub date: Option<String>,
  /// Notas da versão, se houver.
  pub notes: Option<String>,
}

impl UpdateInfo {
  fn from_update(u: &Update) -> Self {
    Self {
      version: u.version.clone(),
      current_version: u.current_version.clone(),
      date: u
        .raw_json
        .get("pub_date")
        .and_then(|d| d.as_str())
        .map(str::to_string),
      notes: u
        .body
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(str::to_string),
    }
  }
}

/// Progresso do download (bytes). `total` é `None` quando o servidor não informa o tamanho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
  pub downloaded: u64,
  pub total: Option<u64>,
}

/// Impede dois downloads/instalações ao mesmo tempo.
static INSTALLING: AtomicBool = AtomicBool::new(false);

/// Classificação de um erro do plugin.
#[derive(Debug, PartialEq, Eq)]
enum CheckError {
  /// Ainda não há `latest.json` publicado (404 etc.): tratado como "sem atualização".
  NoRelease,
  Msg(Msg),
}

fn classify(e: &UpdaterError) -> CheckError {
  match e {
    UpdaterError::ReleaseNotFound => CheckError::NoRelease,
    UpdaterError::Reqwest(_) | UpdaterError::Network(_) => CheckError::Msg(Msg::UpdateNoInternet),
    UpdaterError::Minisign(_)
    | UpdaterError::Base64(_)
    | UpdaterError::SignatureUtf8(_)
    | UpdaterError::SignedVersionMismatch { .. }
    | UpdaterError::MissingSignedVersion => CheckError::Msg(Msg::UpdateSignatureInvalid),
    other => CheckError::Msg(Msg::UpdateFailed(other.to_string())),
  }
}

fn now_secs() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs())
    .unwrap_or(0)
}

/// Consulta o endpoint. `Ok(None)`: sem atualização (ou nenhum release publicado ainda).
async fn fetch_update(app: &AppHandle) -> Result<Option<Update>, Msg> {
  let updater = app
    .updater_builder()
    .timeout(CHECK_TIMEOUT)
    .build()
    .map_err(|e| Msg::UpdateFailed(e.to_string()))?;
  match updater.check().await {
    Ok(u) => Ok(u),
    Err(e) => match classify(&e) {
      CheckError::NoRelease => {
        log::info!("nenhum release com latest.json publicado ainda: {e}");
        Ok(None)
      }
      CheckError::Msg(m) => {
        log::warn!("falha ao verificar atualizações: {e}");
        Err(m)
      }
    },
  }
}

/// Verifica e registra `updater.lastCheck` quando a consulta foi concluída.
async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, Msg> {
  let update = fetch_update(app).await?;
  record_last_check(app);
  Ok(update.as_ref().map(UpdateInfo::from_update))
}

fn record_last_check(app: &AppHandle) {
  let patch = serde_json::json!({ "updater": { "lastCheck": now_secs() } });
  if let Err(e) = crate::settings::update_settings(app.clone(), app.state::<SettingsState>(), patch)
  {
    log::warn!("falha ao salvar updater.lastCheck: {e}");
  }
}

/// Verificação automática da inicialização (chamada no `setup`).
pub fn init(app: &AppHandle) {
  let app = app.clone();
  tauri::async_runtime::spawn(async move {
    tokio::time::sleep(STARTUP_DELAY).await;
    if !app.state::<SettingsState>().get().updater.check_on_startup {
      return;
    }
    match check(&app).await {
      Ok(Some(info)) => {
        log::info!("nova versão disponível: {}", info.version);
        if let Err(e) = app.emit(UPDATE_AVAILABLE_EVENT, &info) {
          log::warn!("falha ao emitir {UPDATE_AVAILABLE_EVENT}: {e}");
        }
      }
      Ok(None) => log::info!("RokuDeck está na versão mais recente"),
      // Sem internet etc.: nada de aviso ao usuário na abertura, só log.
      Err(e) => log::info!("verificação automática de atualização falhou: {e:?}"),
    }
  });
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
  let lang = app.state::<SettingsState>().lang();
  check(&app).await.tr_err(lang)
}

/// Baixa, verifica a assinatura, instala e reinicia. Só retorna em caso de erro
/// (no sucesso o processo é encerrado/reiniciado).
#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, SettingsState>) -> Result<(), String> {
  let lang = state.lang();
  if INSTALLING.swap(true, Ordering::SeqCst) {
    return Err(Msg::UpdateAlreadyInstalling.tr(lang));
  }
  let result = download_and_install(&app).await;
  INSTALLING.store(false, Ordering::SeqCst);
  result.tr_err(lang)?;
  // No Windows o instalador já encerrou o processo e reabre o app; nos demais, reinicia aqui.
  app.restart();
}

async fn download_and_install(app: &AppHandle) -> Result<(), Msg> {
  let update = fetch_update(app).await?.ok_or(Msg::UpdateNotAvailable)?;
  log::info!("baixando a versão {}", update.version);
  let mut downloaded: u64 = 0;
  let mut last_emitted: u64 = 0;
  let emit = |p: Progress| {
    if let Err(e) = app.emit(UPDATE_PROGRESS_EVENT, p) {
      log::warn!("falha ao emitir {UPDATE_PROGRESS_EVENT}: {e}");
    }
  };
  emit(Progress {
    downloaded: 0,
    total: None,
  });
  update
    .download_and_install(
      |chunk, total| {
        downloaded += chunk as u64;
        if should_emit(last_emitted, downloaded, total) {
          last_emitted = downloaded;
          emit(Progress { downloaded, total });
        }
      },
      || {
        log::info!("download concluído, instalando");
        // No Windows o instalador encerra o processo sem `RunEvent::Exit`.
        crate::persist_on_exit(app);
      },
    )
    .await
    .map_err(|e| {
      log::warn!("falha ao instalar a atualização: {e}");
      match classify(&e) {
        CheckError::NoRelease => Msg::UpdateNotAvailable,
        CheckError::Msg(m) => m,
      }
    })
}

/// Limita os eventos de progresso: a cada 1% (ou 256 KiB sem tamanho total) e no fim.
fn should_emit(last: u64, downloaded: u64, total: Option<u64>) -> bool {
  match total {
    Some(t) if t > 0 => downloaded >= t || (downloaded - last) * 100 >= t,
    _ => downloaded - last >= 256 * 1024,
  }
}

#[tauri::command]
pub fn get_app_version(app: AppHandle) -> String {
  app.package_info().version.to_string()
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::i18n::Lang;
  use crate::settings::{Settings, apply_patch};
  use serde_json::json;

  #[test]
  fn defaults_check_on_startup() {
    let s = UpdaterSettings::default();
    assert!(s.check_on_startup);
    assert_eq!(s.last_check, None);
    assert_eq!(Settings::default().updater, s);
    // settings.json antigo, sem o campo: padrão.
    let parsed: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
    assert!(parsed.updater.check_on_startup);
  }

  #[test]
  fn json_shape_and_patch() {
    let v = serde_json::to_value(Settings::default()).unwrap();
    assert_eq!(v["updater"], json!({ "checkOnStartup": true }));
    let s = apply_patch(
      &Settings::default(),
      json!({ "updater": { "checkOnStartup": false, "lastCheck": 1_700_000_000u64 } }),
    )
    .unwrap();
    assert!(!s.updater.check_on_startup);
    assert_eq!(s.updater.last_check, Some(1_700_000_000));
    // O patch parcial preserva o outro campo; null volta ao padrão.
    let s2 = apply_patch(&s, json!({ "updater": { "checkOnStartup": null } })).unwrap();
    assert!(s2.updater.check_on_startup);
    assert_eq!(s2.updater.last_check, Some(1_700_000_000));
    // Tipo errado é recusado.
    assert!(apply_patch(&s, json!({ "updater": { "lastCheck": -1 } })).is_err());
    assert!(apply_patch(&s, json!({ "updater": { "checkOnStartup": "yes" } })).is_err());
  }

  #[test]
  fn classify_errors() {
    assert_eq!(
      classify(&UpdaterError::ReleaseNotFound),
      CheckError::NoRelease
    );
    assert_eq!(
      classify(&UpdaterError::Network("x".into())),
      CheckError::Msg(Msg::UpdateNoInternet)
    );
    assert_eq!(
      classify(&UpdaterError::MissingSignedVersion),
      CheckError::Msg(Msg::UpdateSignatureInvalid)
    );
    assert!(matches!(
      classify(&UpdaterError::EmptyEndpoints),
      CheckError::Msg(Msg::UpdateFailed(_))
    ));
  }

  #[test]
  fn progress_throttle() {
    assert!(!should_emit(0, 5, Some(1000)));
    assert!(should_emit(0, 10, Some(1000)));
    assert!(should_emit(995, 1000, Some(1000)));
    assert!(!should_emit(0, 1000, None));
    assert!(should_emit(0, 256 * 1024, None));
  }

  #[test]
  fn progress_and_info_are_camel_case() {
    let p = serde_json::to_value(Progress {
      downloaded: 1,
      total: Some(2),
    })
    .unwrap();
    assert_eq!(p, json!({ "downloaded": 1, "total": 2 }));
    let i = serde_json::to_value(UpdateInfo {
      version: "0.2.0".into(),
      current_version: "0.1.0".into(),
      date: None,
      notes: None,
    })
    .unwrap();
    assert_eq!(i["currentVersion"], json!("0.1.0"));
  }

  #[test]
  fn messages_translated() {
    assert!(Msg::UpdateNoInternet.tr(Lang::PtBr).contains("internet"));
    assert!(
      Msg::UpdateSignatureInvalid
        .tr(Lang::En)
        .contains("signature")
    );
  }
}
