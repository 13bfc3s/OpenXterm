//! Editing remote files locally and uploading saves.

use super::*;

impl NativeWorkstationApp {
    /// Fetch a remote file into a local temp copy and open it in an
    /// editor when the download finishes (see [`process_transfer_events`]).
    /// Once a second while files are open for editing, notice a save in the
    /// editor: the strip marks the file, and the first unsent save says so,
    /// since the editor is in another tab and the Upload button is not.
    pub(super) fn watch_edit_saves(&mut self, ctx: &eframe::egui::Context) {
        use crate::controllers::remote_edit::FileStamp;

        if self.transfers.browser.active_edits().is_empty() {
            self.remote_edit.saves_checked = None;
            self.remote_edit.saves.retain(|_| false);
            return;
        }
        let now = std::time::Instant::now();
        if let Some(checked) = self.remote_edit.saves_checked {
            let next = checked + EDIT_SAVE_CHECK;
            if now < next {
                ctx.request_repaint_after(next - now);
                return;
            }
        }
        self.remote_edit.saves_checked = Some(now);
        ctx.request_repaint_after(EDIT_SAVE_CHECK);
        let stamp = |path: &std::path::Path| {
            std::fs::metadata(path).ok().map(|meta| FileStamp {
                len: meta.len(),
                modified: meta.modified().ok(),
            })
        };
        let edits = self.transfers.browser.active_edits().to_vec();
        for edit in &edits {
            let base = edit.base_path();
            let seen = self.remote_edit.saves.observe(
                edit.local_path.clone(),
                stamp(&edit.local_path),
                stamp(&base),
                || match (std::fs::read(&edit.local_path), std::fs::read(&base)) {
                    (Ok(local), Ok(base)) => local != base,
                    _ => false,
                },
            );
            if seen.newly {
                let name = edit
                    .remote_path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&edit.remote_path);
                self.notices.info(format!("Saved {name}, not uploaded yet"));
            }
        }
        self.remote_edit
            .saves
            .retain(|path| edits.iter().any(|edit| &edit.local_path == path));
    }

    pub(super) fn edit_remote_file(
        &mut self,
        ctx: &eframe::egui::Context,
        session_name: &str,
        remote: &str,
    ) {
        let Some(staging) = self.remote_edit.staging.as_ref() else {
            self.notices
                .error("could not create private remote-edit staging directory");
            return;
        };
        let local_path = remote_edit_local_path(staging.path(), session_name, remote);
        if let Some(parent) = local_path.parent() {
            if let Err(error) = crate::secure_storage::ensure_private_dir(parent) {
                self.notices
                    .error(format!("could not create edit directory: {error}"));
                return;
            }
        }
        self.sftp.operation.session_name = session_name.to_string();
        self.sftp.operation.action = SftpOperationAction::Download;
        self.sftp.operation.remote_path = remote.to_string();
        self.sftp.operation.local_path = local_path.display().to_string();
        self.sftp.operation.recursive = false;
        self.sftp.operation.conflict_policy = ConflictPolicy::Overwrite;
        let edit = RemoteEdit {
            session_name: session_name.to_string(),
            remote_path: remote.to_string(),
            local_path,
        };
        if let Some(job_id) = self.execute_sftp_operation(ctx) {
            self.transfers
                .browser
                .stage_remote_edit(job_id, EditJob::Open(edit));
        }
    }

    /// The file open for editing at `path` on `session`, if it still is.
    pub(super) fn open_edit(&self, session: &str, path: &str) -> Option<RemoteEdit> {
        self.transfers
            .browser
            .active_edits()
            .iter()
            .find(|edit| edit.session_name == session && edit.remote_path == path)
            .cloned()
    }

    pub(super) fn apply_open_edit_action(
        &mut self,
        ctx: &eframe::egui::Context,
        action: OpenEditAction,
    ) {
        match action {
            OpenEditAction::Upload(edit) => self.upload_edited_file(ctx, &edit),
            OpenEditAction::Done(edit) => {
                self.transfers
                    .browser
                    .active_edits_mut()
                    .retain(|active| active != &edit);
                edit.remove_files();
            }
        }
    }

    /// Start writing an edited copy back: first fetch the server's current
    /// copy, so a change made there since the file was opened is caught
    /// before it is overwritten. The upload follows once the copies match
    /// (see [`Self::finish_edit_job`]).
    pub(super) fn upload_edited_file(&mut self, ctx: &eframe::egui::Context, edit: &RemoteEdit) {
        self.sftp.operation.session_name = edit.session_name.clone();
        self.sftp.operation.action = SftpOperationAction::Download;
        self.sftp.operation.remote_path = edit.remote_path.clone();
        self.sftp.operation.local_path = edit.server_copy_path().display().to_string();
        self.sftp.operation.recursive = false;
        self.sftp.operation.conflict_policy = ConflictPolicy::Overwrite;
        if let Some(job_id) = self.execute_sftp_operation(ctx) {
            self.transfers
                .browser
                .stage_remote_edit(job_id, EditJob::Check(edit.clone()));
        }
    }

    /// Upload the edited copy to `remote_path`: over the original once it is
    /// known to be safe (or the user chose to replace it), or beside it.
    /// Only a write over the original moves the base forward.
    pub(super) fn upload_edit_to(
        &mut self,
        ctx: &eframe::egui::Context,
        edit: &RemoteEdit,
        remote_path: &str,
    ) {
        self.sftp.operation.session_name = edit.session_name.clone();
        self.sftp.operation.action = SftpOperationAction::Upload;
        self.sftp.operation.local_path = edit.local_path.display().to_string();
        self.sftp.operation.remote_path = remote_path.to_string();
        self.sftp.operation.recursive = false;
        // Overwrite for the side copy too. sftp's batch mode cannot refuse to
        // replace a file, and the side copy's name is new by construction:
        // `.mine-` plus a timestamp to the second, so the only file it could
        // land on is the user's own side copy made within the same second.
        self.sftp.operation.conflict_policy = ConflictPolicy::Overwrite;
        if let Some(job_id) = self.execute_sftp_operation(ctx) {
            let job = if remote_path == edit.remote_path {
                EditJob::WriteBack(edit.clone())
            } else {
                EditJob::SideCopy(edit.clone(), remote_path.to_string())
            };
            self.transfers.browser.stage_remote_edit(job_id, job);
        }
    }

    /// The step after an edit job ends: open the editor, compare the server
    /// copy, or record what was written.
    pub(super) fn finish_edit_job(
        &mut self,
        ctx: &eframe::egui::Context,
        job: EditJob,
        result: &Result<(), String>,
    ) {
        use crate::controllers::remote_edit::{says_missing, write_back, WriteBack};

        match (job, result) {
            (EditJob::Open(edit), Ok(())) => {
                let secured = crate::secure_storage::restrict_private_file(&edit.local_path)
                    .and_then(|()| std::fs::copy(&edit.local_path, edit.base_path()).map(|_| ()))
                    .and_then(|()| crate::secure_storage::restrict_private_file(&edit.base_path()));
                if let Err(error) = secured {
                    edit.remove_files();
                    self.notices
                        .error(format!("could not secure downloaded edit copy: {error}"));
                    return;
                }
                // The remote file is now local; open it in an editor and
                // offer write-back.
                let editor = std::env::var("VISUAL")
                    .or_else(|_| std::env::var("EDITOR"))
                    .unwrap_or_default();
                let argv = editor_argv(&editor, &edit.local_path);
                let title = format!("edit {}", edit.remote_path);
                self.open_terminal_tab(&title, argv);
                if !self.transfers.browser.active_edits().contains(&edit) {
                    self.transfers.browser.active_edits_mut().push(edit);
                }
            }
            (EditJob::Open(edit), Err(error)) => {
                let _ = std::fs::remove_file(&edit.local_path);
                self.notices.error(error.clone());
            }
            (EditJob::Check(edit), outcome) => {
                let server = match outcome {
                    Ok(()) => match std::fs::read(edit.server_copy_path()) {
                        Ok(bytes) => Some(bytes),
                        Err(error) => {
                            self.notices.error(format!(
                                "Did not upload {}: could not read the server copy ({error}).",
                                edit.remote_path
                            ));
                            return;
                        }
                    },
                    Err(error) if says_missing(error) => None,
                    Err(error) => {
                        let _ = std::fs::remove_file(edit.server_copy_path());
                        self.notices.error(format!(
                            "Did not upload {}: could not check the server copy first ({error}).",
                            edit.remote_path
                        ));
                        return;
                    }
                };
                let base = match std::fs::read(edit.base_path()) {
                    Ok(base) => base,
                    Err(error) => {
                        self.notices.error(format!(
                            "Did not upload {}: the copy it was opened from is missing ({error}).",
                            edit.remote_path
                        ));
                        return;
                    }
                };
                match write_back(&base, server.as_deref()) {
                    WriteBack::Upload => {
                        let _ = std::fs::remove_file(edit.server_copy_path());
                        let target = edit.remote_path.clone();
                        self.upload_edit_to(ctx, &edit, &target);
                    }
                    kind => self.dialogs.edit_conflict = Some(EditConflict { edit, kind }),
                }
            }
            (EditJob::WriteBack(edit), Ok(())) => {
                // What was uploaded is the server copy now, so it becomes the
                // base the next write-back is checked against.
                if std::fs::copy(&edit.local_path, edit.base_path()).is_ok() {
                    let _ = crate::secure_storage::restrict_private_file(&edit.base_path());
                }
                self.notices.info(format!("Uploaded {}", edit.remote_path));
                self.relist_remote_folder();
            }
            (EditJob::WriteBack(_), Err(error)) => self.notices.error(error.clone()),
            (EditJob::SideCopy(edit, side_copy), Ok(())) => {
                let saved =
                    crate::controllers::remote_edit::side_copy_saved(&edit.remote_path, &side_copy);
                if let Some(active) = self
                    .transfers
                    .browser
                    .active_edits_mut()
                    .iter_mut()
                    .find(|active| **active == edit)
                {
                    active.remote_path = saved.follows;
                }
                // What was uploaded is that file's content now.
                if std::fs::copy(&edit.local_path, edit.base_path()).is_ok() {
                    let _ = crate::secure_storage::restrict_private_file(&edit.base_path());
                }
                self.notices.info(saved.notice);
                self.relist_remote_folder();
            }
            // The edit stays as it was: nothing of the user's is on the
            // server yet, and Upload edits asks again.
            (EditJob::SideCopy(..), Err(error)) => self.notices.error(error.clone()),
        }
    }

    /// The held write-back: what changed on the server, and the ways on.
    pub(super) fn show_edit_conflict(&mut self, ctx: &eframe::egui::Context) {
        use crate::controllers::dialog_focus::Dialog;
        use crate::controllers::remote_edit::{compact_stamp, side_copy_path, WriteBack};
        use eframe::egui::{Align2, RichText, Window};

        let dialog_id = eframe::egui::Id::unique("edit-conflict");
        let Some(conflict) = self.dialogs.edit_conflict.as_ref() else {
            return;
        };
        let name = conflict
            .edit
            .remote_path
            .rsplit('/')
            .next()
            .unwrap_or(&conflict.edit.remote_path)
            .to_string();
        let deleted = conflict.kind == WriteBack::Deleted;
        let title = if deleted {
            format!("{name} was deleted on the server")
        } else {
            format!("{name} changed on the server")
        };
        enum Choice {
            Overwrite,
            SideCopy,
            Differences,
            Cancel,
        }
        let mut choice: Option<Choice> = None;
        let mut open = true;
        Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_max_width(520.0);
                ui.label(
                    RichText::new(format!(
                        "{} \u{00b7} {}",
                        conflict.edit.session_name, conflict.edit.remote_path
                    ))
                    .monospace(),
                );
                ui.add_space(4.0);
                ui.label(if deleted {
                    "It was removed after you opened it. Uploading would put your version back."
                } else {
                    "Someone changed it after you opened it. Uploading over it would discard \
                     their changes."
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let differences = (!deleted).then(|| {
                        ui.button("Show differences")
                            .on_hover_text("Their version against yours, in a new tab")
                    });
                    if differences.as_ref().is_some_and(|button| button.clicked()) {
                        choice = Some(Choice::Differences);
                    }
                    if !deleted
                        && ui
                            .button("Save mine beside it")
                            .on_hover_text("Upload yours under a new name next to theirs")
                            .clicked()
                    {
                        choice = Some(Choice::SideCopy);
                    }
                    let replace = if deleted {
                        "Upload anyway"
                    } else {
                        "Overwrite theirs"
                    };
                    let overwrite = ui.button(replace);
                    let cancel = ui.button("Cancel");
                    dialog_take_keyboard(
                        dialog_id,
                        dialog_default(Dialog::EditConflict, &overwrite, &cancel),
                    );
                    dialog_focus_ring(differences.as_ref().unwrap_or(&overwrite), &cancel);
                    if overwrite.clicked() {
                        choice = Some(Choice::Overwrite);
                    }
                    if cancel.clicked() {
                        choice = Some(Choice::Cancel);
                    }
                });
            });
        if !open || dialog_escape(ctx) {
            choice = choice.or(Some(Choice::Cancel));
        }
        let Some(choice) = choice else {
            return;
        };
        if let Choice::Differences = choice {
            let edit = &conflict.edit;
            let argv = diff_argv(
                &format!("server: {}", edit.remote_path),
                &edit.server_copy_path(),
                "yours",
                &edit.local_path,
            );
            let title = format!("diff {name}");
            // The dialog stays: looking is not deciding.
            self.open_terminal_tab(&title, argv);
            return;
        }
        let Some(conflict) = self.dialogs.edit_conflict.take() else {
            return;
        };
        self.dialog_give_keyboard_back(ctx, dialog_id);
        let edit = conflict.edit;
        match choice {
            Choice::Overwrite => {
                let target = edit.remote_path.clone();
                self.upload_edit_to(ctx, &edit, &target);
            }
            Choice::SideCopy => {
                let stamp = compact_stamp(&crate::terminal_history::local_now());
                let target = side_copy_path(&edit.remote_path, &stamp);
                self.upload_edit_to(ctx, &edit, &target);
            }
            Choice::Differences | Choice::Cancel => {}
        }
        let _ = std::fs::remove_file(edit.server_copy_path());
    }
}
