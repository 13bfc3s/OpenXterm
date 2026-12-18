# Data Model Draft

This is a planning draft. Exact schema depends on the selected stack.

## Session

- id
- name
- description
- host
- port
- username
- auth_method
- identity_file_path
- secret_reference
- tags
- folder_id
- terminal_profile_id
- jump_host_session_id
- keepalive_settings
- port_forwards
- x11_forwarding_enabled
- created_at
- updated_at

## Terminal Profile

- id
- name
- shell_command
- working_directory
- font_family
- font_size
- color_scheme_id
- scrollback_limit
- environment_overrides

## Folder/Tag

- id
- name
- parent_id, for folders
- color/icon, optional

## Transfer Job

- id
- session_id
- direction
- local_path
- remote_path
- status
- bytes_total
- bytes_completed
- error_message
- created_at
- completed_at

## Secret Reference

Secrets should be stored in a platform keyring. The app database should store only a reference, metadata, and audit-friendly timestamps.
