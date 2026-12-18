# Keyboard Shortcuts

Keyboard-first workflows are core to OpenXterm.

## Keyboard Shortcuts

| Action | Shortcut |
| --- | --- |
| Open the command palette | `Ctrl+Shift+P` |
| Open the menu bar (also `F10`, except while a terminal has the keys: there F10 is the program's, as mc and htop quit on it) | `Ctrl+Shift+M` |
| Focus saved-session quick connect, with its text selected | `Ctrl+K` |
| Open a local terminal tab (or fill the focused blank pane of a split) | `Ctrl+Shift+T` |
| Close the active terminal tab | `Ctrl+Shift+W` |
| Open a split tab of blank panes side by side | `Ctrl+Shift+D` |
| Open a split tab of blank panes stacked | `Ctrl+Shift+E` |
| Focus the previous/next terminal pane | `Ctrl+Shift+Left` / `Ctrl+Shift+Right` |
| Focus terminal scrollback search | `Ctrl+Shift+F` |
| Increase terminal font size | `Ctrl++` or `Ctrl+=` |
| Decrease terminal font size | `Ctrl+-` |
| Reset terminal font size to the default | `Ctrl+0` |
| Select the next terminal tab | `Ctrl+PageDown` |
| Select the previous terminal tab | `Ctrl+PageUp` |
| Move the active tab right/left in the strip | `Ctrl+Shift+PageDown` / `Ctrl+Shift+PageUp` |
| Show/hide the contextual sidebar | `Ctrl+Shift+B` |
| Open Settings, with the keyboard in its search field (`Up`/`Down` and `Enter` pick a result) | `Ctrl+,` |
| Go to Remote files and give its listing the keyboard | `Ctrl+Shift+O` |
| Maximize/restore the focused terminal pane | `Ctrl+Shift+Z` |
| Quit (asks first while anything is running); works from Settings, Tunneling and the other tool windows too | `Ctrl+Shift+Q` |
| Toggle fullscreen | `F11` |

In a split tab, a terminal opened from the keyboard (`Ctrl+Shift+T`, quick
connect, the sessions list or the palette) fills the focused pane while it is
blank; move between panes with `Ctrl+Shift+Left` / `Ctrl+Shift+Right`.

These global workstation shortcuts are consumed before terminal input. Other
control-key combinations continue to reach the focused terminal application.

## Saved Sessions List

`Ctrl+K` focuses quick connect; `Down` from there moves into the list. The
row the keys act on has a second outline.

| Action | Key |
| --- | --- |
| Move up/down | `Up` / `Down` |
| First/last session | `Home` / `End` |
| Connect | `Enter` |
| Rename | `F2` |
| Edit the session's settings | `Alt+Enter` |
| Delete (asks first) | `Delete` |
| Clear the selection; again to return to the terminal | `Escape` |

## Confirmation Dialogs

Each opens with the keyboard on its default button: `Enter` answers, `Tab`
and `Shift+Tab` move between its buttons and checkboxes and wrap round at the
ends rather than leaving the dialog, `Escape` cancels. An answer that cannot be undone
(delete, overwrite a server change, run a pasted command) is never the
default. Afterwards the keyboard returns to where it was.

## Menu Bar

`Ctrl+Shift+M` (or `F10` outside a terminal) opens the first menu.

| Action | Key |
| --- | --- |
| Move through the items, skipping separators and greyed-out ones | `Up` / `Down` |
| Previous / next menu | `Left` / `Right` |
| Choose the item | `Enter` |
| Close the menu, giving the keys back | `Escape` |

The tab's right-click actions (Set tab title, Duplicate tab, Close other
tabs, Open session log) are in the Terminal menu and the command palette.

## Forms and Settings

| Action | Key |
| --- | --- |
| Save the session editor's form | `Ctrl+Enter` |
| Change a focused dropdown's choice | `Up` / `Down` |
| Open a focused dropdown's list | `Space` |

A Settings search result opened with `Enter` gives the keyboard to the group
it found: its heading is outlined, and `Tab` goes on to its first setting.

## SFTP Workspace

The two panes take the Remote files keys below, on the pane last touched
(each pane has one selection, so `Shift` moves as a plain arrow does; `F2` is
remote only). `Tab` switches pane; `Ctrl+Left` / `Ctrl+Right` pick the local
or remote one.

## Remote Files Listing

While the Remote files listing has the keyboard (after `Ctrl+Shift+O` or a
click on a row; the row the keys act on is outlined):

| Action | Key |
| --- | --- |
| Move up/down; extend the selection | `Up` / `Down`; `Shift+Up` / `Shift+Down` |
| First/last entry | `Home` / `End` (with `Shift` to extend) |
| Open a folder, or edit a file | `Enter` |
| Parent folder | `Backspace` or `Alt+Up` |
| Rename | `F2` |
| Delete (asks first) | `Delete` |
| Refresh | `F5` |
| Select all | `Ctrl+A` |
| Copy / cut / paste files | `Ctrl+C` / `Ctrl+X` / `Ctrl+V` |
| Clear the selection; again to return to the terminal | `Escape` |

The toolbar's other buttons are in the command palette (`Ctrl+Shift+P`) while
the Remote files pane shows: "Remote files: Upload files here…", "Download
the selection…", "New folder…", "Open terminal here", "Home folder", and the
Follow/Pin switch. Each file open for editing has "Upload edits: <name>" and
"Done editing: <name>".

## Mouse Gestures

| Action | Gesture |
| --- | --- |
| Zoom the terminal font under the pointer | `Ctrl+wheel` (or pinch) |
| Adjust the whole-window UI scale | `Ctrl+Shift+wheel` |
| Resize the sidebar or split panes | Drag the divider |
| Return split panes to equal sizes | Double-click the divider |
| Rename, duplicate, move, or close tabs (also in the Terminal menu and the palette) | Right-click the tab |
| Open a new terminal or session | Click the `+` at the end of the tab strip |
| Open a local terminal | Double-click the empty tab strip |
| Follow a link in the terminal | `Ctrl+click` the link |
| Select past the screen: the terminal scrolls, faster the further out you drag | Drag above or below the terminal |
| Extend a selection to here, even after scrolling | `Shift+click` |
| Reorder tabs | Drag a tab along the strip |
| Close a tab | Middle-click the tab |
| Clear a pane's scrollback | Right-click the terminal |

Each gesture can be disabled individually with the resize locks in
Settings, so a stray drag or wheel tick cannot disturb a finished layout.

## Planned Shortcut Areas

- Open command palette.
- Open session manager.
- Launch selected session.
- Open file transfer for active session.

Final bindings should be chosen after toolkit selection and checked against common Linux desktop conventions.
