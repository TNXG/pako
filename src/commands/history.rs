//! `pako history` implementation.

use owo_colors::{OwoColorize, Stream};

use crate::cli::{HistoryAction, HistoryArgs};
use crate::config::AppConfig;
use crate::error::{PakoError, Result};
use crate::i18n::{catalog, format_msg};

/// A single parsed pacman log entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub timestamp: String,
    pub action: HistoryAction,
    pub package: String,
    pub details: String,
}

fn split_first_token(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(idx) => Some((&trimmed[..idx], &trimmed[idx..])),
        None => Some((trimmed, "")),
    }
}

fn strip_parens(input: &str) -> &str {
    if input.len() >= 2 && input.starts_with('(') && input.ends_with(')') {
        &input[1..input.len() - 1]
    } else {
        input
    }
}

fn parse_line(line: &str) -> Option<HistoryEntry> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    let timestamp = rest[..end].to_string();

    let remainder = rest[end + 1..].trim_start();
    let after_alpm = remainder.strip_prefix("[ALPM] ")?;

    let body = after_alpm.trim_start();
    let (verb, after_verb) = split_first_token(body)?;
    let action = match verb {
        "installed" => HistoryAction::Installed,
        "upgraded" => HistoryAction::Upgraded,
        "removed" => HistoryAction::Removed,
        _ => return None,
    };

    let (package, after_package) = split_first_token(after_verb)?;
    let details = strip_parens(after_package.trim()).to_string();

    Some(HistoryEntry {
        timestamp,
        action,
        package: package.to_string(),
        details,
    })
}

/// Parse pacman log lines, filter them, and return the last `limit` matches in
/// chronological order.
pub fn parse_history_lines(
    content: &str,
    action: HistoryAction,
    filter: Option<&str>,
    limit: usize,
) -> Vec<HistoryEntry> {
    if limit == 0 {
        return Vec::new();
    }

    let needle = filter.map(str::to_lowercase);
    let mut entries = Vec::new();

    for line in content.lines() {
        let Some(entry) = parse_line(line) else {
            continue;
        };
        if action != HistoryAction::All && entry.action != action {
            continue;
        }
        if let Some(needle) = &needle {
            if !entry.package.to_lowercase().contains(needle.as_str()) {
                continue;
            }
        }
        entries.push(entry);
    }

    if entries.len() > limit {
        entries = entries.split_off(entries.len() - limit);
    }
    entries
}

fn action_label(action: HistoryAction) -> String {
    match action {
        HistoryAction::Installed => catalog()
            .history_action_installed
            .if_supports_color(Stream::Stdout, |t| t.green())
            .to_string(),
        HistoryAction::Upgraded => catalog()
            .history_action_upgraded
            .if_supports_color(Stream::Stdout, |t| t.yellow())
            .to_string(),
        HistoryAction::Removed => catalog()
            .history_action_removed
            .if_supports_color(Stream::Stdout, |t| t.red())
            .to_string(),
        HistoryAction::All => catalog().history_action_all.to_string(),
    }
}

fn print_entry(entry: &HistoryEntry) {
    let timestamp = entry
        .timestamp
        .if_supports_color(Stream::Stdout, |t| t.dimmed());
    let label = action_label(entry.action);
    let package = entry
        .package
        .if_supports_color(Stream::Stdout, |t| t.bold());

    if entry.details.is_empty() {
        println!("{timestamp} {label} {package}");
    } else {
        println!("{timestamp} {label} {package} ({})", entry.details);
    }
}

/// Show package transaction history from the pacman log.
pub fn run(args: &HistoryArgs, config: &AppConfig) -> Result<i32> {
    let path = args
        .log_file
        .as_deref()
        .unwrap_or(&config.pacman_log);

    let content = std::fs::read_to_string(path).map_err(|err| {
        let path_display = path.display().to_string();
        let source = err.to_string();
        PakoError::Message(format_msg(
            catalog().history_read_failed,
            &[
                ("path", path_display.as_str()),
                ("source", source.as_str()),
            ],
        ))
    })?;

    let entries = parse_history_lines(
        &content,
        args.action,
        args.filter.as_deref(),
        args.limit,
    );

    if entries.is_empty() {
        println!("{}", catalog().history_empty);
        return Ok(0);
    }

    for entry in &entries {
        print_entry(entry);
    }
    Ok(0)
}
