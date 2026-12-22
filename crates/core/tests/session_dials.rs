use crateseek_core::{ClientConfig, CoreError, Session, SessionEvent};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig, PeerMode};
use crateseek_protocol::{
    ConnectToPeerResponse, ConnectionType, DistributedMessage, DistributedSearch, FileAttribute,
    ParentCandidate, PeerInitMessage, PeerMessage, ServerResponse, ShareFolder, SharedFile,
    read_peer_init,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::time::timeout;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const EVENT_WAIT: Duration = Duration::from_millis(100);

fn blackhole() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 255, 255, 1)), 9)
}

fn shares() -> Vec<ShareFolder> {
    vec![ShareFolder {
        path: "Music\\Album".to_owned(),
        files: vec![SharedFile {
            path: "track.mp3".to_owned(),
            size: 4242,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 320,
            }],
        }],
    }]
}

fn config(server: &MockServer) -> ClientConfig {
    let mut config = ClientConfig::new("alice", "secret", server.addr()).with_listen_port(0);
    config.connect_timeout = CONNECT_TIMEOUT;
    config
}

async fn wait_ready(session: &mut Session) {
    match timeout(
        Duration::from_secs(2),
        session.next_event(Duration::from_secs(1)),
    )
    .await
    .expect("ready timeout")
    .expect("ready")
    {
        SessionEvent::Ready { .. } => {}
        other => panic!("unexpected event: {other:?}"),
    }
}

fn embedded_search(token: u32) -> ServerResponse {
    let encoded = DistributedMessage::Search(DistributedSearch::new("dave", token, "track"))
        .encode()
        .expect("encode search");
    ServerResponse::EmbeddedMessage {
        distrib_code: encoded[0],
        distrib_payload: encoded[1..].to_vec(),
    }
}

async fn assert_event_loop_not_blocked(server: &MockServer, session: &mut Session, token: u32) {
    let started = Instant::now();
    let result = timeout(Duration::from_millis(800), session.next_event(EVENT_WAIT)).await;
    let elapsed = started.elapsed();
    match result {
        Ok(Err(CoreError::Timeout(_))) => {}
        Ok(Ok(event)) => panic!("unexpected event: {event:?}"),
        Ok(Err(err)) => panic!("unexpected error: {err}"),
        Err(_) => panic!("session blocked for {elapsed:?}"),
    }
    assert!(
        elapsed < Duration::from_millis(900),
        "dial blocked event loop for {elapsed:?}"
    );

    server
        .push_to_client("alice", embedded_search(token))
        .await
        .expect("push search");
    let event = timeout(Duration::from_millis(600), async {
        loop {
            match session.next_event(EVENT_WAIT).await {
                Ok(SessionEvent::DistributedSearch { token: got, .. }) if got == token => break,
                Ok(_) => continue,
                Err(CoreError::Timeout(_)) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await;
    assert!(event.is_ok(), "server event delayed while dial pending");
}

#[tokio::test]
async fn peer_address_dial_does_not_block_session() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    server.register_peer_address("slow", blackhole());
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    session
        .send_peer_message("slow", ConnectionType::Peer, PeerMessage::GetShareFileList)
        .await
        .expect("queue peer message");

    assert_event_loop_not_blocked(&server, &mut session, 31).await;
}

#[tokio::test]
async fn connect_to_peer_pierce_does_not_block_session() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    server
        .push_to_client(
            "alice",
            ServerResponse::ConnectToPeer(ConnectToPeerResponse {
                username: "ghost".to_owned(),
                connection_type: ConnectionType::Peer,
                ip: Ipv4Addr::new(10, 255, 255, 1),
                port: 9,
                token: 7,
                privileged: false,
                obfuscation_type: 0,
                obfuscated_port: 0,
            }),
        )
        .await
        .expect("push connect to peer");

    assert_event_loop_not_blocked(&server, &mut session, 32).await;
}

#[tokio::test]
async fn possible_parents_dial_does_not_block_session() {
    let mut server_config = MockServerConfig::new().with_user("alice", "secret");
    server_config = server_config.with_possible_parents(vec![ParentCandidate {
        username: "slowparent".to_owned(),
        ip: Ipv4Addr::new(10, 255, 255, 1),
        port: 9,
    }]);
    let server = MockServer::start(server_config).await.expect("server");
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    assert_event_loop_not_blocked(&server, &mut session, 33).await;
}

#[tokio::test]
async fn direct_peer_dial_connects_and_flushes_queued_messages() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let peer = MockPeer::start(
        MockPeerConfig::new("bob")
            .with_mode(PeerMode::Direct)
            .with_shares(shares()),
    )
    .await
    .expect("peer");
    server.register_peer(&peer);
    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    session
        .send_peer_message("bob", ConnectionType::Peer, PeerMessage::GetShareFileList)
        .await
        .expect("queue share list");
    session
        .send_peer_message("bob", ConnectionType::Peer, PeerMessage::UserInfoRequest)
        .await
        .expect("queue user info");

    let mut connected = false;
    let mut got_list = false;
    let mut got_info = false;
    timeout(Duration::from_secs(5), async {
        while !(connected && got_list && got_info) {
            match session.next_event(Duration::from_millis(200)).await {
                Ok(SessionEvent::PeerConnected {
                    username,
                    connection_type,
                }) if username == "bob" && connection_type == ConnectionType::Peer => {
                    connected = true;
                }
                Ok(SessionEvent::PeerMessage { from, message }) if from == "bob" => match message {
                    PeerMessage::SharedFileListResponse(_) => got_list = true,
                    PeerMessage::UserInfoResponse(_) => got_info = true,
                    _ => {}
                },
                Ok(_) | Err(CoreError::Timeout(_)) => {}
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("direct peer dial and queued messages timed out");
}

#[tokio::test]
async fn file_dial_reports_connection_and_failure() {
    let server = MockServer::start(
        MockServerConfig::new()
            .with_user("alice", "secret")
            .with_connect_failure(),
    )
    .await
    .expect("server");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let peer_task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let init = read_peer_init(&mut stream)
            .await
            .expect("read init")
            .expect("init");
        assert!(matches!(
            init,
            PeerInitMessage::PeerInit {
                connection_type: ConnectionType::File,
                ..
            }
        ));
        let mut token_bytes = [0u8; 4];
        stream.read_exact(&mut token_bytes).await.expect("token");
        u32::from_le_bytes(token_bytes)
    });
    server.register_peer_address("filepeer", addr);

    let closed = TcpListener::bind("127.0.0.1:0").await.expect("closed");
    let closed_addr = closed.local_addr().expect("closed addr");
    drop(closed);
    server.register_peer_address("deadfile", closed_addr);

    let mut session = Session::connect(config(&server)).await.expect("connect");
    wait_ready(&mut session).await;

    session
        .open_file_connection("filepeer", 42)
        .await
        .expect("open file connection");
    let event = timeout(Duration::from_secs(3), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(event @ SessionEvent::FileConnection { .. }) => break event,
                Ok(_) | Err(CoreError::Timeout(_)) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("file connection event timeout");
    match event {
        SessionEvent::FileConnection {
            username,
            token,
            outgoing,
            stream,
        } => {
            assert_eq!(username, "filepeer");
            assert_eq!(token, 42);
            assert!(outgoing);
            drop(stream);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let received_token = timeout(Duration::from_secs(2), peer_task)
        .await
        .expect("peer token timeout")
        .expect("peer task");
    assert_eq!(received_token, 42);

    session
        .open_file_connection("deadfile", 77)
        .await
        .expect("open dead file connection");
    let failed = timeout(Duration::from_secs(3), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(SessionEvent::FileConnectionFailed {
                    username,
                    token,
                    reason,
                }) if username == "deadfile" && token == 77 => break reason,
                Ok(_) | Err(CoreError::Timeout(_)) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("file connection failure event timeout");
    assert!(!failed.is_empty());
}
