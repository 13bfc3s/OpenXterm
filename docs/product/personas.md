# Personas

Status: reviewed for the near-parity MVP. These personas are the approved primary audience for OpenXterm until real user research provides contradicting evidence.

## Primary Personas

### Remote Systems Administrator

Manages many Linux and Unix servers over SSH. Needs fast session search, stable saved sessions, folders/tags/favorites, jump hosts, port forwarding, SFTP, reliable terminal behavior, and clear host-key/security prompts.

Success means they can replace a personal commercial remote-access workstation with OpenXterm for daily remote administration without juggling separate terminal, file-transfer, and tunnel tools.

### DevOps/SRE Engineer

Works with production and staging infrastructure under time pressure. Needs tabs, split panes, persistent layouts, tunnels, jump hosts, network diagnostics, copyable redacted error reports, and safe credential handling.

Success means they can troubleshoot an incident from one Linux-native application while keeping security decisions explicit and auditable.

### Linux Developer

Uses a terminal all day and frequently connects to remote development machines. Needs a polished local terminal, SSH profiles, file transfer, themes, keyboard shortcuts, scrollback search, tmux/vim compatibility, and low latency.

Success means OpenXterm is pleasant enough to become their default terminal while still covering remote workflows.

### Security-Conscious Power User

Wants open-source remote-access tooling with auditable behavior. Needs no plaintext secrets, explicit trust prompts, transparent command execution, sanitized diagnostics, and understandable storage/export behavior.

Success means they can inspect and trust how OpenXterm launches processes, stores secrets, handles host keys, and reports errors.

### Enterprise Linux Desktop User

Needs installation through approved package formats and predictable configuration. Values reproducible builds, policy-friendly storage, documentation, accessibility, and manageable updates.

Success means OpenXterm can be evaluated, packaged, installed, and supported in a controlled Linux desktop environment.

## Secondary Personas

### Trainer or Support Engineer

Runs repeated demos, onboarding sessions, or customer support workflows. Needs session templates, safe export/import without secrets, readable fonts, predictable layouts, and easy reset to a known state.

### Network Troubleshooter

Uses SSH plus bounded diagnostics to understand connectivity issues. Needs ping, DNS, traceroute/tracepath, port connection tests, tunnel status, and clear distinction between local, remote, and network failures.

## Persona Prioritization

1. Remote Systems Administrator.
2. DevOps/SRE Engineer.
3. Linux Developer.
4. Security-Conscious Power User.
5. Enterprise Linux Desktop User.

The secondary personas guide polish and documentation but should not override the primary personas when scope conflicts arise.
