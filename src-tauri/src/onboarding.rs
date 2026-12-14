//! [onboarding] Assistente de primeira execução (issue #7). O backend só
//! guarda se o assistente já foi concluído (ou pulado) e em qual versão; toda
//! a lógica fica no frontend (`src/lib/onboarding.svelte.ts`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OnboardingSettings {
  /// O assistente já foi concluído ou pulado.
  pub completed: bool,
  /// Versão do app em que foi concluído (informativo).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub completed_version: Option<String>,
}

#[cfg(test)]
mod tests {
  use crate::settings::{Settings, apply_patch};
  use serde_json::json;

  #[test]
  fn default_is_not_completed_and_patch_marks_it() {
    let s = Settings::default();
    assert!(!s.onboarding.completed);
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["onboarding"], json!({ "completed": false }));

    let next = apply_patch(
      &s,
      json!({ "onboarding": { "completed": true, "completedVersion": "0.2.0" } }),
    )
    .unwrap();
    assert!(next.onboarding.completed);
    assert_eq!(next.onboarding.completed_version.as_deref(), Some("0.2.0"));
    // settings.json antigo (0.1.0), sem o campo: padrão.
    let old: Settings = serde_json::from_str(r#"{"language":"en"}"#).unwrap();
    assert!(!old.onboarding.completed);
  }
}
