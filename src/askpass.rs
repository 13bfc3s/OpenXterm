//! The `SSH_ASKPASS` helper's own prompt window.
//!
//! OpenSSH re-invokes this binary with the prompt as its only argument. That is
//! a separate process from the running workstation, so it cannot draw into the
//! workstation's window and instead opens its own small one, as `ssh-askpass`
//! and its GTK and KDE variants do.
//!
//! The alternative — talking back to the main process over a socket — was
//! rejected: it needs an authentication handshake so no other local process can
//! ask for secrets, and it fails when the workstation is not running, whereas
//! this works for every `ssh` and `sftp` OpenXterm spawns.
//!
//! The secret only ever travels from this window to stdout, which is the pipe
//! OpenSSH reads. It is never written to a file, never placed in argv, and
//! never logged.
//!
//! # Cancelling cannot be signalled to OpenSSH
//!
//! Returning `None` here exits non-zero and writes nothing, and OpenSSH turns
//! that into an *empty password* rather than an abort. From `readpass.c`:
//!
//! ```text
//! if ((ret = ssh_askpass(askpass, prompt, askpass_hint)) == NULL)
//!         if (!(flags & RP_ALLOW_EOF))
//!                 return xstrdup("");
//! ```
//!
//! and `userauth_passwd` calls `read_passphrase(prompt, 0)` without
//! `RP_ALLOW_EOF`. So a cancelled prompt still costs one authentication
//! attempt against the server, and there is no exit status or output that
//! avoids it.
//!
//! Do not "fix" this by exiting zero — that sends an empty password just the
//! same, and loses the diagnostic on stderr. What limits the damage is
//! `NumberOfPasswordPrompts=1`, set on the argv for password sessions in
//! `crate::ssh` and `crate::sftp`, so cancelling costs one attempt and closes
//! the connection instead of reopening this window twice more.

use std::sync::{Arc, Mutex};

use crate::credentials::CredentialSecret;
use crate::secret_entry::SecretEntry;

/// Ask the user for a secret in a small window of our own.
///
/// `None` means the user cancelled, which the caller turns into a failed
/// authentication rather than an empty password.
pub fn prompt_for_secret(prompt: &str) -> Option<CredentialSecret> {
    // Shared with the frame closure, which must be 'static and so cannot
    // borrow anything here.
    let outcome: Arc<Mutex<Option<CredentialSecret>>> = Arc::new(Mutex::new(None));
    let entry = Arc::new(Mutex::new(SecretEntry::default()));
    let heading = prompt_heading(prompt);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([460.0, 168.0])
            .with_resizable(false)
            .with_decorations(true)
            .with_title("OpenXterm"),
        ..Default::default()
    };

    let frame_outcome = Arc::clone(&outcome);
    let frame_entry = Arc::clone(&entry);
    let mut focused = false;

    let run = eframe::run_ui_native("OpenXterm", options, move |ui, _frame| {
        use eframe::egui;

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(&heading).strong());
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Requested by OpenSSH. Nothing typed here is stored.")
                    .small()
                    .weak(),
            );
            ui.add_space(10.0);

            let mut secret = frame_entry.lock().expect("entry is not poisoned");
            let field = ui.add(
                secret
                    .field()
                    .hint_text("Password")
                    .desired_width(f32::INFINITY),
            );
            // The field is the only thing to type into, so it takes focus on
            // the first frame rather than making the user click it.
            if !focused {
                field.request_focus();
                focused = true;
            }

            let submitted =
                field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let cancelled = ui.input(|input| input.key_pressed(egui::Key::Escape));

            ui.add_space(12.0);
            let mut accept = false;
            let mut reject = false;
            ui.horizontal(|ui| {
                // Cancel sits first so a stray Return cannot land on it.
                if ui.button("Cancel").clicked() {
                    reject = true;
                }
                if ui.button("Unlock").clicked() {
                    accept = true;
                }
            });

            if accept || submitted {
                *frame_outcome.lock().expect("outcome is not poisoned") = Some(secret.take());
                ui.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if reject || cancelled {
                *frame_outcome.lock().expect("outcome is not poisoned") = None;
                ui.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    });

    if run.is_err() {
        // No display, or no GPU surface. Say so on stderr, which OpenSSH shows
        // the user, rather than returning an empty password.
        eprintln!(
            "openxterm askpass: cannot open a prompt window. \
             Store the session's password in the keyring, or run OpenXterm \
             from a graphical session."
        );
        return None;
    }

    let answer = outcome.lock().expect("outcome is not poisoned").take();
    // An empty box is a cancellation, not an empty password.
    answer.filter(|secret| !secret.expose().is_empty())
}

/// Trim OpenSSH's prompt down to something that reads as a window heading.
///
/// OpenSSH prompts arrive with a trailing colon and sometimes a newline
/// (`"deploy@app.example.com's password: "`), which looks wrong as a label.
pub fn prompt_heading(prompt: &str) -> String {
    let trimmed = prompt.trim().trim_end_matches(':').trim();
    if trimmed.is_empty() {
        "Password required".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::prompt_heading;

    #[test]
    fn openssh_prompts_are_trimmed_into_a_heading() {
        // OpenSSH prompts arrive with a trailing colon and trailing space.
        assert_eq!(
            prompt_heading("deploy@app.example.com's password: "),
            "deploy@app.example.com's password"
        );
        assert_eq!(
            prompt_heading("Enter passphrase for key '/home/a/.ssh/id_ed25519': "),
            "Enter passphrase for key '/home/a/.ssh/id_ed25519'"
        );
        // Never show an empty heading.
        assert_eq!(prompt_heading("   "), "Password required");
        assert_eq!(prompt_heading(":"), "Password required");
    }
}
