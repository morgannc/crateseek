use crate::MockError;
use crate::peer_session::{
    PendingIndirect, build_search_response, handle_incoming_connection, send_direct_response,
};
use crateseek_protocol::{DistributedMessage, PeerMessage, ShareFolder};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerMode {
    Direct,
    Indirect,
}

#[derive(Debug, Clone)]
pub struct MockPeerConfig {
    pub username: String,
    pub mode: PeerMode,
    pub shares: Vec<ShareFolder>,
    pub delay: Duration,
    pub queue_place: u32,
    pub upload_denied_reason: Option<String>,
    pub upload_failed: bool,
    pub auto_transfer: bool,
    pub file_sources: HashMap<String, PathBuf>,
    pub interrupt_after: Option<u64>,
    pub distributed_messages: Vec<DistributedMessage>,
    pub(crate) interrupt_used: Arc<AtomicBool>,
}

impl MockPeerConfig {
    pub fn new(username: impl Into<String>) -> Self {
        Self {
            username: username.into(),
            mode: PeerMode::Direct,
            shares: Vec::new(),
            delay: Duration::ZERO,
            queue_place: 1,
            upload_denied_reason: None,
            upload_failed: false,
            auto_transfer: false,
            file_sources: HashMap::new(),
            interrupt_after: None,
            distributed_messages: Vec::new(),
            interrupt_used: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn with_mode(mut self, mode: PeerMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_shares(mut self, shares: Vec<ShareFolder>) -> Self {
        self.shares = shares;
        self
    }

    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn with_queue_place(mut self, place: u32) -> Self {
        self.queue_place = place;
        self
    }

    pub fn with_upload_denied(mut self, reason: impl Into<String>) -> Self {
        self.upload_denied_reason = Some(reason.into());
        self
    }

    pub fn with_upload_failure(mut self) -> Self {
        self.upload_failed = true;
        self
    }

    pub fn with_auto_transfer(mut self) -> Self {
        self.auto_transfer = true;
        self
    }

    pub fn with_file_source(
        mut self,
        virtual_path: impl Into<String>,
        local_path: impl Into<PathBuf>,
    ) -> Self {
        self.file_sources
            .insert(virtual_path.into(), local_path.into());
        self
    }

    pub fn with_interrupt_after(mut self, bytes: u64) -> Self {
        self.interrupt_after = Some(bytes);
        self
    }

    pub fn with_distributed_messages(mut self, messages: Vec<DistributedMessage>) -> Self {
        self.distributed_messages = messages;
        self
    }
}

pub enum FanoutCommand {
    Direct {
        searcher_addr: SocketAddr,
        token: u32,
        query: String,
        ack: oneshot::Sender<()>,
    },
    Indirect {
        searcher_addr: SocketAddr,
        token: u32,
        query: String,
        pierce_token: u32,
        ack: oneshot::Sender<()>,
    },
}

pub struct MockPeer {
    username: String,
    addr: SocketAddr,
    mode: PeerMode,
    fanout_tx: mpsc::Sender<FanoutCommand>,
    received: Arc<Mutex<Vec<PeerMessage>>>,
    received_distributed: Arc<Mutex<Vec<DistributedMessage>>>,
}

impl MockPeer {
    pub async fn start(config: MockPeerConfig) -> Result<Self, MockError> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let (fanout_tx, fanout_rx) = mpsc::channel(32);
        let username = config.username.clone();
        let mode = config.mode;
        let received = Arc::new(Mutex::new(Vec::new()));
        let received_actor = received.clone();
        let received_distributed = Arc::new(Mutex::new(Vec::new()));
        let received_distributed_actor = received_distributed.clone();
        tokio::spawn(async move {
            run_peer_actor(
                listener,
                config,
                fanout_rx,
                received_actor,
                received_distributed_actor,
            )
            .await;
        });
        Ok(Self {
            username,
            addr,
            mode,
            fanout_tx,
            received,
            received_distributed,
        })
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn mode(&self) -> PeerMode {
        self.mode
    }

    pub(crate) fn fanout_sender(&self) -> mpsc::Sender<FanoutCommand> {
        self.fanout_tx.clone()
    }

    pub fn received_messages(&self) -> Vec<PeerMessage> {
        match self.received.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    pub fn received_distributed_messages(&self) -> Vec<DistributedMessage> {
        match self.received_distributed.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

async fn run_peer_actor(
    listener: TcpListener,
    config: MockPeerConfig,
    mut fanout_rx: mpsc::Receiver<FanoutCommand>,
    received: Arc<Mutex<Vec<PeerMessage>>>,
    received_distributed: Arc<Mutex<Vec<DistributedMessage>>>,
) {
    let pending: Arc<Mutex<HashMap<u32, PendingIndirect>>> = Arc::new(Mutex::new(HashMap::new()));
    loop {
        tokio::select! {
            command = fanout_rx.recv() => {
                let Some(command) = command else { break };
                handle_fanout(&config, command, &pending, &received);
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { break };
                let config = config.clone();
                let pending = pending.clone();
                let received = received.clone();
                let received_distributed = received_distributed.clone();
                tokio::spawn(async move {
                    handle_incoming_connection(
                        stream,
                        config,
                        pending,
                        received,
                        received_distributed,
                    )
                    .await;
                });
            }
        }
    }
}

fn handle_fanout(
    config: &MockPeerConfig,
    command: FanoutCommand,
    pending: &Arc<Mutex<HashMap<u32, PendingIndirect>>>,
    received: &Arc<Mutex<Vec<PeerMessage>>>,
) {
    match command {
        FanoutCommand::Direct {
            searcher_addr,
            token,
            query,
            ack,
        } => {
            let response = build_search_response(config, token, &query);
            if let Some(response) = response {
                let config = config.clone();
                let received = received.clone();
                tokio::spawn(async move {
                    send_direct_response(config, searcher_addr, response, received).await;
                });
            }
            let _ = ack.send(());
        }
        FanoutCommand::Indirect {
            searcher_addr,
            token,
            query,
            pierce_token,
            ack,
        } => {
            if let Some(response) = build_search_response(config, token, &query)
                && let Ok(mut guard) = pending.lock()
            {
                guard.insert(
                    pierce_token,
                    PendingIndirect {
                        response,
                        client_addr: searcher_addr,
                    },
                );
            }
            let _ = ack.send(());
        }
    }
}
