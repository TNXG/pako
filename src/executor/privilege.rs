use std::ffi::OsStr;

use owo_colors::{OwoColorize, Stream, Style};

use crate::executor::ResolvedCommand;

/// Returns true when the current effective user id is root.
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn is_safe_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'_' | b'@' | b'%' | b'+' | b'=' | b':' | b',' | b'.' | b'/' | b'-'
        )
}

/// POSIX single-quotes a token when it is empty or contains any unsafe byte.
fn quote_token(token: &str) -> String {
    if !token.is_empty() && token.bytes().all(is_safe_char) {
        return token.to_string();
    }
    let mut out = String::with_capacity(token.len() + 2);
    out.push('\'');
    for ch in token.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn quote_os(token: &OsStr) -> String {
    quote_token(&token.to_string_lossy())
}

/// Renders a command as a human-readable, copy-paste-safe string.
pub fn format_command(cmd: &ResolvedCommand) -> String {
    let mut out = String::new();
    out.push_str(&quote_os(cmd.program.as_os_str()));
    for arg in &cmd.args {
        out.push(' ');
        out.push_str(&quote_os(arg.as_os_str()));
    }
    out
}

/// Prints a colored command preview to stderr so stdout stays clean for piping.
pub fn print_command_preview(cmd: &ResolvedCommand, dry_run: bool, note: Option<&str>) {
    let rendered = format_command(cmd);
    let lead = if dry_run {
        crate::i18n::catalog().dry_run_lead
    } else {
        "→ "
    };
    let lead_style = if dry_run {
        Style::new().yellow().bold()
    } else {
        Style::new().cyan().bold()
    };
    let note_suffix = note
        .filter(|s| !s.is_empty())
        .map(|s| format!(" ({s})"))
        .unwrap_or_default();

    eprintln!(
        "{}{}{}",
        lead.if_supports_color(Stream::Stderr, |t| t.style(lead_style)),
        rendered.if_supports_color(Stream::Stderr, |t| t.bold()),
        note_suffix.if_supports_color(Stream::Stderr, |t| t.dimmed()),
    );
}
