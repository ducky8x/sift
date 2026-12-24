use std::io::Write;
use std::process::{Command, Stdio};

#[cfg(target_os = "macos")]
const TOOLS: &[&[&str]] = &[&["pbcopy"]];
#[cfg(windows)]
const TOOLS: &[&[&str]] = &[&["clip"]];
#[cfg(not(any(target_os = "macos", windows)))]
const TOOLS: &[&[&str]] = &[&["wl-copy"], &["xclip", "-selection", "clipboard"], &["xsel", "--clipboard", "--input"]];

pub fn copy(words: &str) -> bool {
    TOOLS.iter().any(|tool| hand_over(tool, words).unwrap_or(false))
}

fn hand_over(tool: &[&str], words: &str) -> std::io::Result<bool> {
    let mut command = Command::new(tool[0]);
    command.args(&tool[1..]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn()?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(words.as_bytes())?;
    }
    Ok(child.wait()?.success())
}
