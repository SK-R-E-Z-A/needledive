//! Spoken replies through the built-in Windows voice (System.Speech). It runs in a PowerShell
//! child process, so no new crates are needed. The text goes over stdin, which avoids any
//! escaping problems on the command line.

use std::io::Write;
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Speaker {
    child: Option<Child>,
}

impl Speaker {
    /// Speaks `text`, replacing whatever is being said.
    pub fn say(&mut self, text: &str) {
        self.stop();
        let text = clip(text.trim());
        if text.is_empty() {
            return;
        }
        const SCRIPT: &str = "[Console]::InputEncoding = [Text.Encoding]::UTF8; \
            $t = [Console]::In.ReadToEnd(); \
            Add-Type -AssemblyName System.Speech; \
            $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
            $s.Speak($t); $s.Dispose()";
        let mut command = Command::new("powershell");
        command
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        if let Ok(mut child) = command.spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            self.child = Some(child);
        }
    }

    /// Stops speaking at once.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Keeps replies short: long status text is cut at a word boundary.
fn clip(text: &str) -> String {
    const LIMIT: usize = 220;
    if text.chars().count() <= LIMIT {
        return text.to_owned();
    }
    let cut: String = text.chars().take(LIMIT).collect();
    match cut.rfind(' ') {
        Some(at) => cut[..at].to_owned(),
        None => cut,
    }
}

#[cfg(test)]
mod tests {
    use super::clip;

    #[test]
    fn long_replies_are_cut_at_a_word() {
        let long = "word ".repeat(100);
        let cut = clip(&long);
        assert!(cut.chars().count() <= 220);
        assert!(!cut.ends_with(' '));
        assert_eq!(clip("Opened Calculator"), "Opened Calculator");
    }
}
