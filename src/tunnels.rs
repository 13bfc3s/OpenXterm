use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum PortForwardKind {
    Local,
    Remote,
    Dynamic,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PortForward {
    kind: PortForwardKind,
    bind_host: String,
    bind_port: u16,
    destination_host: Option<String>,
    destination_port: Option<u16>,
}

impl PortForward {
    pub fn new(
        kind: PortForwardKind,
        bind_host: impl Into<String>,
        bind_port: u16,
        destination_host: impl Into<String>,
        destination_port: u16,
    ) -> Self {
        Self {
            kind,
            bind_host: bind_host.into(),
            bind_port,
            destination_host: Some(destination_host.into()),
            destination_port: Some(destination_port),
        }
    }

    pub fn local(
        bind_port: u16,
        destination_host: impl Into<String>,
        destination_port: u16,
    ) -> Self {
        Self::new(
            PortForwardKind::Local,
            "127.0.0.1",
            bind_port,
            destination_host,
            destination_port,
        )
    }

    pub fn remote(
        bind_port: u16,
        destination_host: impl Into<String>,
        destination_port: u16,
    ) -> Self {
        Self::new(
            PortForwardKind::Remote,
            "127.0.0.1",
            bind_port,
            destination_host,
            destination_port,
        )
    }

    pub fn dynamic(bind_port: u16) -> Self {
        Self {
            kind: PortForwardKind::Dynamic,
            bind_host: "127.0.0.1".to_string(),
            bind_port,
            destination_host: None,
            destination_port: None,
        }
    }

    /// A dynamic (SOCKS) forward listening on `bind_host`.
    pub fn dynamic_on(bind_host: impl Into<String>, bind_port: u16) -> Self {
        Self {
            bind_host: bind_host.into(),
            ..Self::dynamic(bind_port)
        }
    }

    pub fn validate(&self) -> Result<(), Vec<TunnelValidationError>> {
        let mut errors = Vec::new();

        if self.bind_host.trim().is_empty() {
            errors.push(TunnelValidationError::MissingBindHost);
        }
        if self.bind_port == 0 {
            errors.push(TunnelValidationError::InvalidBindPort);
        }
        if self.kind != PortForwardKind::Dynamic {
            if self
                .destination_host
                .as_deref()
                .unwrap_or_default()
                .trim()
                .is_empty()
            {
                errors.push(TunnelValidationError::MissingDestinationHost);
            }
            if self.destination_port == Some(0) || self.destination_port.is_none() {
                errors.push(TunnelValidationError::InvalidDestinationPort);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn kind(&self) -> PortForwardKind {
        self.kind
    }

    pub fn bind_host(&self) -> &str {
        &self.bind_host
    }

    pub fn bind_port(&self) -> u16 {
        self.bind_port
    }

    pub fn destination_host(&self) -> Option<&str> {
        self.destination_host.as_deref()
    }

    pub fn destination_port(&self) -> Option<u16> {
        self.destination_port
    }

    pub fn ssh_flag(&self) -> &'static str {
        match self.kind {
            PortForwardKind::Local => "-L",
            PortForwardKind::Remote => "-R",
            PortForwardKind::Dynamic => "-D",
        }
    }

    pub fn ssh_spec(&self) -> String {
        match self.kind {
            PortForwardKind::Local | PortForwardKind::Remote => format!(
                "{}:{}:{}:{}",
                self.bind_host,
                self.bind_port,
                self.destination_host.as_deref().unwrap_or_default(),
                self.destination_port.unwrap_or_default()
            ),
            PortForwardKind::Dynamic => format!("{}:{}", self.bind_host, self.bind_port),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TunnelValidationError {
    MissingBindHost,
    InvalidBindPort,
    MissingDestinationHost,
    InvalidDestinationPort,
}

/// Whether something is accepting TCP connections at `address:port`.
///
/// Used by the tunnel status viewer: a local (`-L`) or dynamic (`-D`)
/// forward whose ssh is up should be listening on its bind address
/// ([`crate::controllers::port_forwards::probe_address`]), so a refused
/// connection means the forward failed. Local connects resolve at once, but a
/// short timeout bounds the worst case so the UI thread never stalls.
pub fn port_is_listening(address: std::net::IpAddr, port: u16) -> bool {
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let address = SocketAddr::new(address, port);
    TcpStream::connect_timeout(&address, Duration::from_millis(150)).is_ok()
}
