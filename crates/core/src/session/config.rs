use crate::share::ShareIndex;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub username: String,
    pub password: String,
    pub server_addr: SocketAddr,
    pub listen_ip: IpAddr,
    pub listen_port: u16,
    pub connect_timeout: Duration,
    pub io_timeout: Duration,
    pub peer_idle_timeout: Duration,
    pub shares: ShareIndex,
}

impl ClientConfig {
    pub fn new(
        username: impl Into<String>,
        password: impl Into<String>,
        server_addr: SocketAddr,
    ) -> Self {
        Self {
            username: username.into(),
            password: password.into(),
            server_addr,
            listen_ip: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            listen_port: 2234,
            connect_timeout: Duration::from_secs(10),
            io_timeout: Duration::from_secs(10),
            peer_idle_timeout: Duration::from_secs(120),
            shares: ShareIndex::default(),
        }
    }

    pub fn with_listen_port(mut self, port: u16) -> Self {
        self.listen_port = port;
        self
    }

    pub fn with_shares(mut self, shares: ShareIndex) -> Self {
        self.shares = shares;
        self
    }
}
