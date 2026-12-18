//! Text buffers of the quick-connect forms (network, serial, telnet, insecure
//! protocols, remote desktop) and the credential draft. View state: what the
//! user is typing, not what is saved.

use super::*;

#[derive(Default)]
pub(super) struct ConnectForms {
    pub(super) credential: CredentialDraft,
    pub(super) network_target: String,
    pub(super) network_port: String,
    pub(super) serial_device: String,
    pub(super) serial_baud: String,
    pub(super) telnet_host: String,
    pub(super) telnet_port: String,
    pub(super) insecure_host: String,
    pub(super) insecure_user: String,
    pub(super) insecure_port: String,
    pub(super) remote_desktop_target: String,
    pub(super) remote_desktop_user: String,
}
