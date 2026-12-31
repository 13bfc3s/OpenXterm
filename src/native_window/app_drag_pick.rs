//! Drag-out, file pickers, remote clipboard, follow.

use super::*;

impl NativeWorkstationApp {
    /// Note whether files are being dragged in from the desktop and, where the
    /// window system allows, where the pointer is. winit sends no pointer
    /// movement during such a drag, so the position is polled from the X
    /// server and a frame is scheduled to keep the outline following it.
    pub(super) fn track_desktop_drag(
        &mut self,
        ctx: &eframe::egui::Context,
        frame: &eframe::Frame,
    ) {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

        self.sftp.drop_into = None;
        // Made on the first frame rather than the first drag: the drag's
        // position messages are only seen once this is watching for them.
        let pointer = self
            .render
            .window_pointer
            .get_or_insert_with(|| {
                let display = frame.display_handle().ok().map(|handle| handle.as_raw());
                frame.window_handle().ok().and_then(|handle| {
                    crate::x11_pointer::WindowPointer::for_window(handle.as_raw(), display)
                })
            })
            .as_ref();
        let (hovering, dropped) = ctx.input(|input| {
            (
                !input.raw.hovered_files.is_empty(),
                !input.raw.dropped_files.is_empty(),
            )
        });
        if !hovering && !dropped {
            if self.sftp.desktop_drag.take().is_some() {
                if let Some(pointer) = pointer {
                    pointer.drag_ended();
                }
            }
            return;
        }
        if hovering {
            let position = pointer.and_then(crate::x11_pointer::WindowPointer::position);
            let ppp = ctx.pixels_per_point();
            self.sftp.desktop_drag =
                Some(position.map(|(x, y)| eframe::egui::pos2(x / ppp, y / ppp)));
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        // On the drop frame the hover is over; the last position stands.
    }

    /// Notice remote rows dragged out of the window and let go there: a drop
    /// on another application cannot take remote files, so ask where to save
    /// them instead.
    ///
    /// The drag stays the window's own, so it can still end on a folder row;
    /// only a release while the pointer is outside counts. The X server says
    /// where the pointer is; without one, egui losing the pointer is the
    /// sign.
    pub(super) fn drive_drag_out(&mut self, ctx: &eframe::egui::Context) {
        let payload = eframe::egui::DragAndDrop::payload::<FileDragPayload>(ctx)
            .filter(|payload| payload.from_remote);
        let Some(payload) = payload else {
            // The drag is over; where the pointer last was decides.
            if let Some(paths) = self.sftp.drag_out.take() {
                self.pick_download_folder(ctx, paths);
            }
            return;
        };
        // The pointer leaves the window without egui hearing much of it, so
        // keep looking while the row is held.
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        let size = ctx.content_rect().size() * ctx.pixels_per_point();
        let outside = match self.render.window_pointer.as_ref().and_then(Option::as_ref) {
            Some(pointer) => pointer.query().is_some_and(|position| {
                crate::controllers::drag_out::left_window(position, (size.x, size.y))
            }),
            None => ctx.input(|input| input.pointer.hover_pos().is_none()),
        };
        self.sftp.drag_out = outside.then(|| payload.paths().cloned().collect());
    }

    /// Ask the desktop's folder picker where `paths` should be downloaded,
    /// without blocking the window while it is open.
    pub(super) fn pick_download_folder(
        &mut self,
        ctx: &eframe::egui::Context,
        paths: Vec<std::path::PathBuf>,
    ) {
        if paths.is_empty() || self.sftp.download_pick.is_some() {
            return;
        }
        let parent = self
            .render
            .window_pointer
            .as_ref()
            .and_then(Option::as_ref)
            .map(|pointer| format!("x11:{:x}", pointer.window()))
            .unwrap_or_default();
        let title = match paths.as_slice() {
            [one] => format!(
                "Download {}",
                one.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            ),
            many => format!("Download {} items", many.len()),
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let picked = crate::folder_portal::pick_folder(&parent, &title, "Download here");
            let _ = sender.send(picked);
            ctx.request_repaint();
        });
        self.sftp.download_pick = Some((paths, receiver));
    }

    /// Start the downloads the folder picker answered for.
    pub(super) fn service_download_pick(&mut self, ctx: &eframe::egui::Context) {
        let Some((_, receiver)) = &self.sftp.download_pick else {
            return;
        };
        let picked = match receiver.try_recv() {
            Ok(picked) => picked,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Ok(None),
        };
        let Some((paths, _)) = self.sftp.download_pick.take() else {
            return;
        };
        let folder = match picked {
            Ok(Some(folder)) => folder,
            // Cancelled.
            Ok(None) => return,
            // No portal to ask (a bare window manager): the local pane's
            // folder, as the Download menu always used, and say so.
            Err(error) => {
                let folder = self.local_pane_dir();
                self.notices.warn(format!(
                    "no folder picker is available ({error}); downloading to {}",
                    folder.display()
                ));
                folder
            }
        };
        for path in &paths {
            self.download_remote_entry(ctx, path, &folder);
        }
    }

    /// Ask the desktop's file picker for files to upload into `directory` on
    /// `session`, without blocking the window while it is open.
    pub(super) fn pick_upload_files(
        &mut self,
        ctx: &eframe::egui::Context,
        session: &str,
        directory: &str,
    ) {
        if self.sftp.upload_pick.is_some() {
            return;
        }
        let parent = self
            .render
            .window_pointer
            .as_ref()
            .and_then(Option::as_ref)
            .map(|pointer| format!("x11:{:x}", pointer.window()))
            .unwrap_or_default();
        let title = format!("Upload to {directory} on {session}");
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let picked = crate::folder_portal::pick_files(&parent, &title, "Upload");
            let _ = sender.send(picked);
            ctx.request_repaint();
        });
        let target = remote_files_toolbar::UploadTarget {
            session: session.to_string(),
            directory: directory.to_string(),
        };
        self.sftp.upload_pick = Some((target, receiver));
    }

    /// Queue the uploads the file picker answered for, if the browser is
    /// still where they were picked for.
    pub(super) fn service_upload_pick(&mut self, ctx: &eframe::egui::Context) {
        let Some((_, receiver)) = &self.sftp.upload_pick else {
            return;
        };
        let picked = match receiver.try_recv() {
            Ok(picked) => picked,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Ok(Vec::new()),
        };
        let Some((target, _)) = self.sftp.upload_pick.take() else {
            return;
        };
        let files = match picked {
            Ok(files) => files,
            Err(error) => {
                self.notices.warn(format!(
                    "no file picker is available ({error}); drag files onto the listing to \
                     upload them"
                ));
                return;
            }
        };
        if files.is_empty() {
            return;
        }
        let here = self.browser_path();
        if !target.still_matches(self.transfers.browser.browser_session(), here.as_deref()) {
            self.notices.warn(format!(
                "not uploaded: the file browser left {} on {} while the picker was open",
                target.directory, target.session
            ));
            return;
        }
        for file in &files {
            self.upload_local_entry(ctx, file);
        }
    }

    /// Paste the Remote files clipboard into `into` on `session`: copies on
    /// the server, or moves for a Cut, each under a name free in `into`.
    pub(super) fn paste_remote_clipboard(
        &mut self,
        ctx: &eframe::egui::Context,
        session: &str,
        into: &std::path::Path,
    ) {
        let Some(clipboard) = self
            .sftp
            .remote_clipboard
            .clone()
            .filter(|clipboard| clipboard.pastes_into(session))
        else {
            return;
        };
        let taken: Vec<String> = self
            .sftp
            .file_browser
            .as_ref()
            .map(|browser| {
                browser
                    .entries()
                    .iter()
                    .map(|entry| entry.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let paste = remote_clipboard::plan_paste(&clipboard, &into.to_string_lossy(), &taken);
        for step in &paste.steps {
            self.sftp.operation = SftpOperationDraft {
                session_name: session.to_string(),
                action: if step.moves {
                    SftpOperationAction::Rename
                } else {
                    SftpOperationAction::Copy
                },
                remote_path: step.from.clone(),
                new_remote_path: step.to.clone(),
                // The destination name is free, and a move must not replace
                // whatever appears there meanwhile.
                conflict_policy: ConflictPolicy::FailIfExists,
                recursive: step.directory && !step.moves,
                // Paste is the deliberate act, and nothing is overwritten.
                confirmed: true,
                ..SftpOperationDraft::default()
            };
            let _ = self.execute_sftp_operation(ctx);
        }
        if !paste.refused.is_empty() {
            self.notices.warn(paste.refused.join("; "));
        }
        // A cut is used up by its paste, as in a file manager; a copy can be
        // pasted again.
        if clipboard.cut {
            self.sftp.remote_clipboard = None;
        }
    }

    /// Switch the remote browser between following the terminal's folder and
    /// staying pinned where it is. Turning following on catches up with the
    /// shell at once rather than at its next `cd`.
    pub(super) fn set_remote_follow(&mut self, follow: bool) {
        self.prefs.sftp_auto_follow = follow;
        if let Err(error) = self.prefs.save() {
            self.notices
                .error(format!("could not save settings: {error}"));
        }
        if !follow {
            return;
        }
        if let Some(path) = self.sftp.remote_follow.last_reported().map(str::to_owned) {
            if self.browser_path().as_deref() != Some(path.as_str()) {
                self.follow_remote_to(path);
            }
        }
    }
}
