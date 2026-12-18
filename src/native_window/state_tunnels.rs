//! Port forwarding: the supervisor's decisions, the running `ssh -L/-R/-D`
//! processes, their probes, and the exposure confirmation.

use super::*;

#[derive(Default)]
pub(super) struct Tunnels {
    /// Standalone tunnels: what is wanted and when to restart it.
    pub(super) supervisor: crate::controllers::tunnel_supervisor::TunnelSupervisor,
    /// Cached local-bind-port probes for the tunnel status viewer, so the
    /// UI does not open a TCP connection per port on every frame.
    pub(super) probes:
        std::collections::HashMap<(std::net::IpAddr, u16), (bool, std::time::Instant)>,
    /// The `ssh -N` process behind each running standalone tunnel.
    pub(super) processes: std::collections::HashMap<String, TunnelProcess>,
    /// A tunnel action waiting for the user to accept that other computers
    /// will be able to use the tunnel.
    pub(super) exposure_confirm: Option<(String, TunnelAction)>,
}
