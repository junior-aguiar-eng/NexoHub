//! Fronteira do núcleo nativo de aplicação do NexoHub.

pub mod anchor_tools;
pub mod atomic_file;
mod blob_store;
pub mod capabilities;
pub mod cloud_identity;
pub mod commands;
pub mod domain;
pub mod error;
pub mod grant_broker;
pub mod hardening;
pub mod language_tool;
mod migrations;
pub mod office_engine;
pub mod overlay_tools;
pub mod pdf_tools;
pub mod python_engine;
mod sidecar;
pub mod storage;
pub mod text_tools;

pub use error::{CoreError, CoreResult, ErrorCode};
pub use storage::ProjectStore;

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Identifica o núcleo nativo em diagnósticos sem expor capacidades nativas.
#[must_use]
pub const fn component_name() -> &'static str {
    "nexohub-core"
}

#[cfg(test)]
mod tests {
    use super::component_name;

    #[test]
    fn exposes_stable_component_name() {
        assert_eq!(component_name(), "nexohub-core");
    }
}
