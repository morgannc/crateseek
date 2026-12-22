use crate::MockError;
use crate::config::MockServerConfig;
use crate::peer::{FanoutCommand, MockPeer, PeerMode};
use crateseek_protocol::{
    ConnectToPeerResponse, ConnectionType, LoginResponse, PeerAddress, ServerRequest,
    ServerResponse, password_checksum, read_server_request, write_server_response,
};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio::time::sleep;

#[derive(Clone)]
struct PeerRegistration {
    username: String,
    addr: SocketAddr,
    mode: PeerMode,
    fanout_tx: Option<mpsc::Sender<FanoutCommand>>,
}

struct ServerState {
    config: MockServerConfig,
    peers: HashMap<String, PeerRegistration>,
    connected: HashMap<String, mpsc::Sender<ServerResponse>>,
    next_token: u32,
    received: Vec<ServerRequest>,
}

pub struct MockServer {
    addr: SocketAddr,
    state: Arc<Mutex<ServerState>>,
}

impl MockServer {
    pub async fn start(config: MockServerConfig) -> Result<Self, MockError> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let state = Arc::new(Mutex::new(ServerState {
            config,
            peers: HashMap::new(),
            connected: HashMap::new(),
            next_token: 1000,
            received: Vec::new(),
        }));
        let accept_state = state.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, peer_addr)) = listener.accept().await else {
                    break;
                };
                let state = accept_state.clone();
                tokio::spawn(async move {
                    handle_client(stream, peer_addr, state).await;
                });
            }
        });
        Ok(Self { addr, state })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn received_requests(&self) -> Vec<ServerRequest> {
        lock_state(&self.state).received.clone()
    }

    pub fn register_peer(&self, peer: &MockPeer) {
        let mut state = lock_state(&self.state);
        state.peers.insert(
            peer.username().to_owned(),
            PeerRegistration {
                username: peer.username().to_owned(),
                addr: peer.addr(),
                mode: peer.mode(),
                fanout_tx: Some(peer.fanout_sender()),
            },
        );
    }

    pub fn register_peer_address(&self, username: &str, addr: SocketAddr) {
        let mut state = lock_state(&self.state);
        state.peers.insert(
            username.to_owned(),
            PeerRegistration {
                username: username.to_owned(),
                addr,
                mode: PeerMode::Direct,
                fanout_tx: None,
            },
        );
    }

    pub async fn push_to_client(
        &self,
        username: &str,
        message: ServerResponse,
    ) -> Result<(), MockError> {
        let sender = lock_state(&self.state).connected.get(username).cloned();
        let Some(sender) = sender else {
            return Err(MockError::NotConnected(username.to_owned()));
        };
        sender
            .send(message)
            .await
            .map_err(|_| MockError::ChannelClosed)
    }
}

fn lock_state(state: &Arc<Mutex<ServerState>>) -> MutexGuard<'_, ServerState> {
    match state.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn to_v4(ip: IpAddr) -> Ipv4Addr {
    match ip {
        IpAddr::V4(ip) => ip,
        IpAddr::V6(_) => Ipv4Addr::LOCALHOST,
    }
}

async fn delay(state: &Arc<Mutex<ServerState>>) {
    let duration = lock_state(state).config.response_delay;
    if !duration.is_zero() {
        sleep(duration).await;
    }
}

async fn handle_client(stream: TcpStream, peer_addr: SocketAddr, state: Arc<Mutex<ServerState>>) {
    let (mut read_half, mut write_half) = stream.into_split();
    let (tx, mut rx) = mpsc::channel::<ServerResponse>(64);
    let writer = tokio::spawn(async move {
        while let Some(message) = rx.recv().await {
            if write_server_response(&mut write_half, &message)
                .await
                .is_err()
            {
                break;
            }
        }
    });

    let mut logged_in: Option<String> = None;
    let mut wait_port: Option<u16> = None;

    loop {
        let request = match read_server_request(&mut read_half).await {
            Ok(Some(request)) => request,
            _ => break,
        };
        if matches!(
            request,
            ServerRequest::ConnectToPeer { .. } | ServerRequest::CantConnectToPeer { .. }
        ) {
            lock_state(&state).received.push(request.clone());
        }
        match request {
            ServerRequest::Login(login) => {
                let config = lock_state(&state).config.clone();
                if !config.response_delay.is_zero() {
                    sleep(config.response_delay).await;
                }
                if let Some(failure) = &config.login_failure {
                    let _ = tx
                        .send(ServerResponse::Login(LoginResponse::Rejected {
                            reason: failure.reason.clone(),
                            detail: failure.detail.clone(),
                        }))
                        .await;
                    break;
                }
                match config.users.get(&login.username) {
                    Some(password) if *password == login.password => {
                        logged_in = Some(login.username.clone());
                        lock_state(&state)
                            .connected
                            .insert(login.username.clone(), tx.clone());
                        let response = ServerResponse::Login(LoginResponse::Accepted {
                            motd: "Welcome to mock Soulseek".to_owned(),
                            ip: to_v4(peer_addr.ip()),
                            checksum: password_checksum(&login.password),
                            supporter: false,
                        });
                        if tx.send(response).await.is_err() {
                            break;
                        }
                    }
                    Some(_) => {
                        let response = ServerResponse::Login(LoginResponse::Rejected {
                            reason: "INVALIDPASS".to_owned(),
                            detail: None,
                        });
                        let _ = tx.send(response).await;
                        break;
                    }
                    None => {
                        let response = ServerResponse::Login(LoginResponse::Rejected {
                            reason: "INVALIDUSERNAME".to_owned(),
                            detail: Some("Unknown user.".to_owned()),
                        });
                        let _ = tx.send(response).await;
                        break;
                    }
                }
            }
            ServerRequest::SetWaitPort(port) => {
                if let Ok(port) = u16::try_from(port) {
                    wait_port = Some(port);
                }
            }
            ServerRequest::GetPeerAddress(username) => {
                delay(&state).await;
                let peer_addr_found = lock_state(&state)
                    .peers
                    .get(&username)
                    .map(|peer| peer.addr);
                let response = match peer_addr_found {
                    Some(addr) => ServerResponse::PeerAddress(PeerAddress {
                        username,
                        ip: to_v4(addr.ip()),
                        port: u32::from(addr.port()),
                        obfuscation_type: 0,
                        obfuscated_port: 0,
                    }),
                    None => ServerResponse::PeerAddress(PeerAddress {
                        username,
                        ip: Ipv4Addr::UNSPECIFIED,
                        port: 0,
                        obfuscation_type: 0,
                        obfuscated_port: 0,
                    }),
                };
                if tx.send(response).await.is_err() {
                    break;
                }
            }
            ServerRequest::FileSearch { token, query } => {
                if logged_in.is_none() {
                    continue;
                }
                delay(&state).await;
                let searcher_addr = SocketAddr::new(peer_addr.ip(), wait_port.unwrap_or(0));
                let peers: Vec<PeerRegistration> =
                    lock_state(&state).peers.values().cloned().collect();
                for peer in peers {
                    let Some(fanout_tx) = peer.fanout_tx.clone() else {
                        continue;
                    };
                    match peer.mode {
                        PeerMode::Direct => {
                            let (ack_tx, ack_rx) = oneshot::channel();
                            let command = FanoutCommand::Direct {
                                searcher_addr,
                                token,
                                query: query.clone(),
                                ack: ack_tx,
                            };
                            if fanout_tx.send(command).await.is_err() {
                                continue;
                            }
                            let _ = ack_rx.await;
                        }
                        PeerMode::Indirect => {
                            let pierce_token = {
                                let mut state = lock_state(&state);
                                let value = state.next_token;
                                state.next_token = state.next_token.wrapping_add(1);
                                value
                            };
                            let (ack_tx, ack_rx) = oneshot::channel();
                            let command = FanoutCommand::Indirect {
                                searcher_addr,
                                token,
                                query: query.clone(),
                                pierce_token,
                                ack: ack_tx,
                            };
                            if fanout_tx.send(command).await.is_err() {
                                continue;
                            }
                            let _ = ack_rx.await;
                            let response = ServerResponse::ConnectToPeer(ConnectToPeerResponse {
                                username: peer.username.clone(),
                                connection_type: ConnectionType::Peer,
                                ip: to_v4(peer.addr.ip()),
                                port: u32::from(peer.addr.port()),
                                token: pierce_token,
                                privileged: false,
                                obfuscation_type: 0,
                                obfuscated_port: 0,
                            });
                            if tx.send(response).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            }
            ServerRequest::ConnectToPeer {
                token,
                username,
                connection_type,
            } => {
                delay(&state).await;
                let fail = lock_state(&state).config.fail_connect_to_peer;
                if fail {
                    let response = ServerResponse::CantConnectToPeer { token };
                    if tx.send(response).await.is_err() {
                        break;
                    }
                    continue;
                }
                let target = lock_state(&state).connected.get(&username).cloned();
                if let Some(target) = target {
                    let requester = logged_in.clone().unwrap_or_default();
                    let requester_addr = SocketAddr::new(peer_addr.ip(), wait_port.unwrap_or(0));
                    let response = ServerResponse::ConnectToPeer(ConnectToPeerResponse {
                        username: requester,
                        connection_type,
                        ip: to_v4(requester_addr.ip()),
                        port: u32::from(requester_addr.port()),
                        token,
                        privileged: false,
                        obfuscation_type: 0,
                        obfuscated_port: 0,
                    });
                    let _ = target.send(response).await;
                }
            }
            ServerRequest::HaveNoParent(no_parent) => {
                if no_parent {
                    let parents = lock_state(&state).config.possible_parents.clone();
                    if !parents.is_empty() {
                        delay(&state).await;
                        if tx
                            .send(ServerResponse::PossibleParents(parents))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                }
            }
            ServerRequest::UserSearch { .. }
            | ServerRequest::AcceptChildren(_)
            | ServerRequest::CantConnectToPeer { .. }
            | ServerRequest::BranchLevel(_)
            | ServerRequest::BranchRoot(_) => {}
        }
    }

    if let Some(username) = logged_in {
        lock_state(&state).connected.remove(&username);
    }
    drop(tx);
    let _ = writer.await;
}
