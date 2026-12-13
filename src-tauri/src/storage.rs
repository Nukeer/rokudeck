//! Arquivos JSON na pasta de dados do app (`app_data_dir`), com gravação
//! atômica. Usado por `known.rs` e `settings.rs`; novas funcionalidades que
//! precisem persistir estado (ex.: uso diário do controle parental) podem
//! reutilizar.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::i18n::Msg;

/// Caminho de `name` dentro da pasta de dados do app.
pub fn data_file(app: &AppHandle, name: &str) -> Result<PathBuf, Msg> {
  app
    .path()
    .app_data_dir()
    .map(|d| d.join(name))
    .map_err(|e| Msg::AppDataDirUnavailable(e.to_string()))
}

/// Grava num arquivo temporário e renomeia, para não corromper em caso de
/// queda. Cria a pasta se preciso. O erro de E/S volta como texto, para quem
/// chama escolher a mensagem.
pub fn write_atomic(path: &Path, contents: &str) -> Result<(), WriteError> {
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir).map_err(|e| WriteError::CreateDir(e.to_string()))?;
  }
  let tmp = path.with_extension("json.tmp");
  std::fs::write(&tmp, contents).map_err(|e| WriteError::Write(e.to_string()))?;
  std::fs::rename(&tmp, path).map_err(|e| WriteError::Write(e.to_string()))
}

/// Falha de [`write_atomic`].
#[derive(Debug)]
pub enum WriteError {
  CreateDir(String),
  Write(String),
}

impl WriteError {
  /// Converte em [`Msg`]; `on_write` monta a mensagem específica do arquivo.
  pub fn into_msg(self, on_write: impl FnOnce(String) -> Msg) -> Msg {
    match self {
      WriteError::CreateDir(e) => Msg::DataDirCreateFailed(e),
      WriteError::Write(e) => on_write(e),
    }
  }
}
