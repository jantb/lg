//! Which model answers, and where that choice is saved.
//!
//! Every answer comes from the `claude` CLI, run once per request with its
//! tools turned off; what is chosen here is only which Claude model it asks for.

use anyhow::Result;

/// The `models` fields the settings modal edits.
const MODAL_FIELDS: [&str; 1] = ["claude_model"];

/// The model requests ask for, in the words the CLI takes, or what the CLI
/// falls back to when nothing names one. Never blocks.
pub fn current_model() -> String {
    let model = configured_claude_model();
    if model.is_empty() {
        "claude default".to_string()
    } else {
        model
    }
}

/// The Claude model requests ask for: `LG_LLM_MODEL`, else Settings'
/// `models.claude_model`, else the Claude agent profile's model. Empty when
/// nothing names one and the CLI's default applies.
pub fn configured_claude_model() -> String {
    if let Some(model) = env_model() {
        return model;
    }
    let configured = crate::preferences::load().config.models.claude_model;
    let model = if configured.trim().is_empty() {
        crate::agents::claude_profile().model
    } else {
        configured
    };
    model.trim().to_string()
}

/// Whether `LG_LLM_MODEL` decides the model, over anything saved.
pub fn env_model_active() -> bool {
    env_model().is_some()
}

/// The file the settings modal saves the model to.
pub fn config_file_display() -> String {
    crate::preferences::scope_path(crate::preferences::Scope::User)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "$HOME/.config/lg/preferences.toml".to_string())
}

/// Save the Claude model chosen in the settings modal.
///
/// It goes into the preferences at the user scope, or in a file more specific
/// still that already decides the models, so the choice saved is the one that
/// answers next. An empty model clears the choice, leaving the agent profile's
/// model or the CLI's default to answer.
pub fn save_llm_settings(model: &str) -> Result<()> {
    let model = model.trim();
    if model.chars().any(|ch| ch == '\n' || ch == '\r') {
        anyhow::bail!("model must fit on one line");
    }
    if model.is_empty() {
        return clear_saved_llm_settings();
    }
    let mut fields = serde_json::Map::new();
    fields.insert("claude_model".into(), model.into());
    crate::preferences::save_fields(crate::preferences::Scope::User, "models", fields)
}

pub fn clear_saved_llm_settings() -> Result<()> {
    crate::preferences::clear_fields(crate::preferences::Scope::User, "models", &MODAL_FIELDS)
}

fn env_model() -> Option<String> {
    std::env::var("LG_LLM_MODEL")
        .ok()
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty())
}
