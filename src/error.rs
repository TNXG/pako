//! Shared error types and result alias for `pako`.

/// Top-level error type for all `pako` operations.
#[derive(Debug)]
pub enum PakoError {
    NoBackendFound { searched: String },
    BackendNotFound { backend: String },
    InvalidBackend(String),
    InvalidLang(String),
    UnsupportedFeature {
        backend: String,
        feature: String,
        hint: String,
    },
    MixedPackageTargets,
    MissingTool { tool: String, hint: String },
    ConfigLoad {
        path: String,
        source: std::io::Error,
    },
    ConfigParse {
        path: String,
        source: toml::de::Error,
    },
    StateSerialize(String),
    Io(std::io::Error),
    CommandFailed { command: String, code: i32 },
    Message(String),
}

impl std::fmt::Display for PakoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::i18n::{catalog, format_msg};
        let c = catalog();
        match self {
            PakoError::NoBackendFound { searched } => {
                f.write_str(&format_msg(c.err_no_backend, &[("searched", searched)]))
            }
            PakoError::BackendNotFound { backend } => {
                f.write_str(&format_msg(c.err_backend_not_found, &[("backend", backend)]))
            }
            PakoError::InvalidBackend(backend) => {
                f.write_str(&format_msg(c.err_invalid_backend, &[("backend", backend)]))
            }
            PakoError::InvalidLang(lang) => {
                f.write_str(&format_msg(c.err_invalid_lang, &[("lang", lang)]))
            }
            PakoError::UnsupportedFeature {
                backend,
                feature,
                hint,
            } => f.write_str(&format_msg(
                c.err_unsupported_feature,
                &[("backend", backend), ("feature", feature), ("hint", hint)],
            )),
            PakoError::MixedPackageTargets => f.write_str(c.err_mixed_targets),
            PakoError::MissingTool { tool, hint } => f.write_str(&format_msg(
                c.err_missing_tool,
                &[("tool", tool), ("hint", hint)],
            )),
            PakoError::ConfigLoad { path, source } => {
                let source = source.to_string();
                f.write_str(&format_msg(
                    c.err_config_load,
                    &[("path", path), ("source", &source)],
                ))
            }
            PakoError::ConfigParse { path, source } => {
                let source = source.to_string();
                f.write_str(&format_msg(
                    c.err_config_parse,
                    &[("path", path), ("source", &source)],
                ))
            }
            PakoError::StateSerialize(source) => {
                f.write_str(&format_msg(c.err_state_serialize, &[("source", source)]))
            }
            PakoError::Io(source) => {
                let source = source.to_string();
                f.write_str(&format_msg(c.err_io, &[("source", &source)]))
            }
            PakoError::CommandFailed { command, code } => {
                let code = code.to_string();
                f.write_str(&format_msg(
                    c.err_command_failed,
                    &[("command", command), ("code", &code)],
                ))
            }
            PakoError::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PakoError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PakoError::ConfigLoad { source, .. } => Some(source),
            PakoError::ConfigParse { source, .. } => Some(source),
            PakoError::Io(source) => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for PakoError {
    fn from(source: std::io::Error) -> Self {
        PakoError::Io(source)
    }
}

/// Convenience result alias used across the crate.
pub type Result<T> = std::result::Result<T, PakoError>;

impl PakoError {
    /// Exit code to return from `main`.
    ///
    /// Propagates the child process exit code for [`PakoError::CommandFailed`]
    /// and falls back to `1` for every other error variant.
    pub fn exit_code(&self) -> i32 {
        match self {
            PakoError::CommandFailed { code, .. } => *code,
            _ => 1,
        }
    }
}
