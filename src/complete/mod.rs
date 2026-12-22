//! Dynamic shell completion support for `pako`.

pub mod provider;
pub mod shells;

/// Generates a shell completion script, enhancing Zsh, Bash, and Fish.
pub fn generate_completion(
    shell: clap_complete::Shell,
    cmd: &mut clap::Command,
    out: &mut impl std::io::Write,
) -> std::io::Result<()> {
    let mut buf = Vec::new();
    clap_complete::generate(shell, cmd, "pako", &mut buf);
    let base = String::from_utf8_lossy(&buf);
    let script = match shell {
        clap_complete::Shell::Zsh => shells::enhance_zsh(&base),
        clap_complete::Shell::Bash => shells::enhance_bash(&base),
        clap_complete::Shell::Fish => shells::enhance_fish(&base),
        _ => base.into_owned(),
    };
    out.write_all(script.as_bytes())
}

/// Runs the hidden completion provider and prints one candidate per line.
pub fn run_complete(kind: &str, prefix: Option<&str>) -> i32 {
    let items = provider::complete_kind(kind, prefix.unwrap_or(""));
    let mut stdout = std::io::stdout().lock();
    for item in items {
        use std::io::Write;
        let _ = writeln!(stdout, "{item}");
    }
    0
}
