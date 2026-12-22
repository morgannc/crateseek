use crate::error::CoreError;
use crate::peer::{accept_handshake, connect_tcp};
use crate::share::ShareIndex;
use crateseek_protocol::{
    ConnectionType, DistributedMessage, FileSearchResponse, LoginResponse, PeerInitMessage,
    PeerMessage, ProtocolError, ServerRequest, ServerResponse, read_server_response,
    write_server_request,
};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::tcp::OwnedWriteHalf;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

mod distributed;
mod handlers;
mod peers;
mod reader;

const CHANNEL_CAPACITY: usize = 64;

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

type PeerKey = (String, ConnectionType);

struct PeerHandle {
    conn_id: u64,
    writer: Arc<Mutex<OwnedWriteHalf>>,
    task: JoinHandle<()>,
}

struct PendingAddress {
    conn_type: ConnectionType,
    queued: Vec<PeerMessage>,
}

struct PendingIndirect {
    username: String,
    conn_type: ConnectionType,
    queued: Vec<PeerMessage>,
}

struct ParentInfo {
    addr: Option<SocketAddr>,
    level: Option<i32>,
    root: Option<String>,
}

enum IncomingHandshake {
    Ok(TcpStream, PeerInitMessage),
    Failed,
}

enum PeerEvent {
    Message {
        conn_id: u64,
        username: String,
        conn_type: ConnectionType,
        message: PeerMessage,
    },
    Distributed {
        conn_id: u64,
        username: String,
        message: DistributedMessage,
    },
    Closed {
        conn_id: u64,
        key: PeerKey,
    },
}

pub struct Session {
    config: ClientConfig,
    server: TcpStream,
    listener: TcpListener,
    listen_port: u16,
    handshake_tx: mpsc::Sender<IncomingHandshake>,
    handshake_rx: mpsc::Receiver<IncomingHandshake>,
    peer_tx: mpsc::Sender<PeerEvent>,
    peer_rx: mpsc::Receiver<PeerEvent>,
    peers: HashMap<PeerKey, PeerHandle>,
    pending_address: HashMap<String, PendingAddress>,
    pending_indirect: HashMap<u32, PendingIndirect>,
    pending_file: HashMap<String, VecDeque<u32>>,
    queued_events: VecDeque<SessionEvent>,
    next_token: u32,
    next_conn_id: u64,
    shares: ShareIndex,
    branch_level: i32,
    branch_root: String,
    parent: Option<String>,
    parents: HashMap<String, ParentInfo>,
    ready: Option<SessionEvent>,
}

impl Session {
    pub async fn connect(config: ClientConfig) -> Result<Self, CoreError> {
        let listener = TcpListener::bind((config.listen_ip, config.listen_port)).await?;
        let listen_port = listener.local_addr()?.port();
        let mut server = connect_tcp(config.server_addr, config.connect_timeout).await?;

        let login = ServerRequest::Login(crateseek_protocol::LoginRequest::new(
            config.username.clone(),
            config.password.clone(),
        ));
        timeout(config.io_timeout, write_server_request(&mut server, &login))
            .await
            .map_err(|_| CoreError::Timeout("login send"))??;

        let response = timeout(config.io_timeout, read_server_response(&mut server))
            .await
            .map_err(|_| CoreError::Timeout("login response"))??;
        let ready = match response {
            Some(ServerResponse::Login(LoginResponse::Accepted {
                motd,
                ip,
                supporter,
                ..
            })) => SessionEvent::Ready {
                motd,
                ip,
                supporter,
            },
            Some(ServerResponse::Login(LoginResponse::Rejected { reason, detail })) => {
                return Err(CoreError::LoginRejected { reason, detail });
            }
            Some(_) => return Err(CoreError::UnexpectedServerMessage("login")),
            None => return Err(CoreError::ServerClosed),
        };

        let (handshake_tx, handshake_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let (peer_tx, peer_rx) = mpsc::channel(CHANNEL_CAPACITY);
        let branch_root = config.username.clone();
        let mut session = Self {
            shares: config.shares.clone(),
            config,
            server,
            listener,
            listen_port,
            handshake_tx,
            handshake_rx,
            peer_tx,
            peer_rx,
            peers: HashMap::new(),
            pending_address: HashMap::new(),
            pending_indirect: HashMap::new(),
            pending_file: HashMap::new(),
            queued_events: VecDeque::new(),
            next_token: 1,
            next_conn_id: 1,
            branch_level: 0,
            branch_root,
            parent: None,
            parents: HashMap::new(),
            ready: Some(ready),
        };
        session
            .send_server(ServerRequest::SetWaitPort(u32::from(listen_port)))
            .await?;
        session.send_have_no_parent().await?;
        Ok(session)
    }

    pub fn listen_port(&self) -> u16 {
        self.listen_port
    }

    pub fn username(&self) -> &str {
        &self.config.username
    }

    pub fn shares(&self) -> &ShareIndex {
        &self.shares
    }

    pub fn set_shares(&mut self, shares: ShareIndex) {
        self.shares = shares;
    }

    async fn send_server(&mut self, msg: ServerRequest) -> Result<(), CoreError> {
        timeout(
            self.config.io_timeout,
            write_server_request(&mut self.server, &msg),
        )
        .await
        .map_err(|_| CoreError::Timeout("server write"))??;
        Ok(())
    }

    fn allocate_token(&mut self) -> u32 {
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1).max(1);
        token
    }

    async fn send_have_no_parent(&mut self) -> Result<(), CoreError> {
        let root = self.config.username.clone();
        self.send_server(ServerRequest::HaveNoParent(true)).await?;
        self.send_server(ServerRequest::BranchRoot(root)).await?;
        self.send_server(ServerRequest::BranchLevel(0)).await?;
        self.send_server(ServerRequest::AcceptChildren(false))
            .await?;
        Ok(())
    }

    pub async fn send_peer_message(
        &mut self,
        username: &str,
        connection_type: ConnectionType,
        message: PeerMessage,
    ) -> Result<(), CoreError> {
        self.send_or_queue_peer(username, connection_type, message)
            .await
    }

    pub async fn open_file_connection(
        &mut self,
        username: &str,
        token: u32,
    ) -> Result<(), CoreError> {
        self.pending_file
            .entry(username.to_owned())
            .or_default()
            .push_back(token);
        self.send_server(ServerRequest::GetPeerAddress(username.to_owned()))
            .await?;
        Ok(())
    }

    pub async fn search(&mut self, query: &str) -> Result<u32, CoreError> {
        let token = self.allocate_token();
        self.send_server(ServerRequest::FileSearch {
            token,
            query: query.to_owned(),
        })
        .await?;
        Ok(token)
    }

    pub async fn next_event(&mut self, wait: Duration) -> Result<SessionEvent, CoreError> {
        if let Some(event) = self.ready.take() {
            return Ok(event);
        }
        if let Some(event) = self.queued_events.pop_front() {
            return Ok(event);
        }
        let deadline = sleep(wait);
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                _ = &mut deadline => return Err(CoreError::Timeout("session event")),
                response = timeout(self.config.io_timeout, read_server_response(&mut self.server)) => {
                    let frame = match response {
                        Ok(Ok(frame)) => frame,
                        Ok(Err(ProtocolError::UnknownCode { kind, code })) => {
                            tracing::debug!(kind, code, "ignoring unknown server message");
                            continue;
                        }
                        Ok(Err(err))
                            if matches!(
                                err,
                                ProtocolError::Io(_)
                                    | ProtocolError::UnexpectedEof
                                    | ProtocolError::InvalidFrameLength(_)
                                    | ProtocolError::FrameTooLarge { .. }
                            ) =>
                        {
                            return Err(err.into());
                        }
                        Ok(Err(err)) => {
                            tracing::debug!(error = %err, "ignoring malformed server message");
                            continue;
                        }
                        Err(_) => return Err(CoreError::Timeout("server read")),
                    };
                    match frame {
                        Some(msg) => {
                            if let Some(event) = self.handle_server_response(msg).await? {
                                return Ok(event);
                            }
                        }
                        None => return Err(CoreError::ServerClosed),
                    }
                }
                accepted = self.listener.accept() => {
                    let (stream, _) = accepted?;
                    let tx = self.handshake_tx.clone();
                    let duration = self.config.connect_timeout;
                    tokio::spawn(async move {
                        let result = match accept_handshake(stream, duration).await {
                            Ok((stream, msg)) => IncomingHandshake::Ok(stream, msg),
                            Err(_) => IncomingHandshake::Failed,
                        };
                        let _ = tx.send(result).await;
                    });
                }
                Some(handshake) = self.handshake_rx.recv() => {
                    if let Some(event) = self.handle_handshake(handshake).await? {
                        return Ok(event);
                    }
                }
                Some(event) = self.peer_rx.recv() => {
                    if let Some(event) = self.handle_peer_event(event).await? {
                        return Ok(event);
                    }
                }
            }
        }
    }
}
