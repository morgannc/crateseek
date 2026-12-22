use crateseek_protocol::{ConnectionType, FileSearchResponse, PeerMessage};
use std::net::Ipv4Addr;
use tokio::net::TcpStream;

#[derive(Debug)]
pub enum SessionEvent {
    Ready {
        motd: String,
        ip: Ipv4Addr,
        supporter: bool,
    },
    PeerConnected {
        username: String,
        connection_type: ConnectionType,
    },
    PeerDisconnected {
        username: String,
        connection_type: ConnectionType,
    },
    PeerMessage {
        from: String,
        message: PeerMessage,
    },
    SearchResult {
        from: String,
        response: FileSearchResponse,
    },
    DistributedSearch {
        from: String,
        token: u32,
        query: String,
    },
    PeerConnectFailed {
        username: String,
    },
    FileConnection {
        username: String,
        token: u32,
        outgoing: bool,
        stream: TcpStream,
    },
    FileConnectionFailed {
        username: String,
        token: u32,
        reason: String,
    },
}
