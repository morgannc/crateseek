use crateseek_core::{ClientConfig, CoreError, Session, SessionEvent, ShareIndex};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig, PeerMode};
use crateseek_protocol::{
    ConnectionType, DistributedMessage, DistributedSearch, FileAttribute, LoginResponse,
    PeerMessage, ServerRequest, ServerResponse, ShareFolder, SharedFile, password_checksum,
    read_server_request, write_raw_frame, write_server_response,
};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::time::timeout;

fn test_shares() -> ShareIndex {
    ShareIndex::new(vec![ShareFolder {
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
    }])
}

async fn wait_for_search_result(
    session: &mut Session,
    token: u32,
) -> crateseek_protocol::FileSearchResponse {
    let result = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_secs(2)).await {
                Ok(SessionEvent::SearchResult { response, .. }) if response.token == token => {
                    return response;
                }
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await;
    match result {
        Ok(response) => response,
        Err(_) => panic!("timed out waiting for search result"),
    }
}

async fn run_search(peer_mode: PeerMode) {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("mock server");
    let peer = MockPeer::start(
        MockPeerConfig::new("bob")
            .with_mode(peer_mode)
            .with_shares(test_shares().folders().to_vec()),
    )
    .await
    .expect("mock peer");
    server.register_peer(&peer);

    let config = ClientConfig::new("alice", "secret", server.addr())
        .with_listen_port(0)
        .with_shares(test_shares());
    let mut session = Session::connect(config).await.expect("connect");
    match session
        .next_event(Duration::from_secs(2))
        .await
        .expect("ready")
    {
        SessionEvent::Ready { motd, .. } => assert!(motd.contains("mock")),
        other => panic!("unexpected first event: {other:?}"),
    }

    let token = session.search("track").await.expect("search");
    let response = wait_for_search_result(&mut session, token).await;
    assert_eq!(response.username, "bob");
    assert_eq!(response.public_files.len(), 1);
    assert_eq!(response.public_files[0].path, "Music\\Album\\track.mp3");
    assert_eq!(response.public_files[0].size, 4242);
}

#[tokio::test]
async fn login_search_get_result_direct() {
    run_search(PeerMode::Direct).await;
}

#[tokio::test]
async fn login_search_get_result_indirect() {
    run_search(PeerMode::Indirect).await;
}

#[tokio::test]
async fn login_rejected_reports_reason() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("mock server");
    let config = ClientConfig::new("alice", "wrong", server.addr()).with_listen_port(0);
    let error = match Session::connect(config).await {
        Ok(_) => panic!("login must fail"),
        Err(error) => error,
    };
    assert!(matches!(error, CoreError::LoginRejected { reason, .. } if reason == "INVALIDPASS"));

    let server = MockServer::start(
        MockServerConfig::new().with_login_failure("SVRFULL", Some("try later".to_owned())),
    )
    .await
    .expect("mock server");
    let config = ClientConfig::new("alice", "secret", server.addr()).with_listen_port(0);
    let error = match Session::connect(config).await {
        Ok(_) => panic!("login must fail"),
        Err(error) => error,
    };
    assert!(matches!(
        error,
        CoreError::LoginRejected { reason, detail }
            if reason == "SVRFULL" && detail.as_deref() == Some("try later")
    ));
}

#[tokio::test]
async fn embedded_distributed_search_is_answered() {
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("mock server");
    let searcher = MockPeer::start(MockPeerConfig::new("dave"))
        .await
        .expect("mock peer");
    server.register_peer(&searcher);

    let config = ClientConfig::new("alice", "secret", server.addr())
        .with_listen_port(0)
        .with_shares(test_shares());
    let mut session = Session::connect(config).await.expect("connect");
    let _ = session
        .next_event(Duration::from_secs(2))
        .await
        .expect("ready");

    let encoded = DistributedMessage::Search(DistributedSearch::new("dave", 77, "track"))
        .encode()
        .expect("encode");
    let response = ServerResponse::EmbeddedMessage {
        distrib_code: encoded[0],
        distrib_payload: encoded[1..].to_vec(),
    };
    server
        .push_to_client("alice", response)
        .await
        .expect("push embedded message");

    let event = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_secs(2)).await {
                Ok(SessionEvent::DistributedSearch { from, token, query }) => {
                    assert_eq!(from, "dave");
                    assert_eq!(token, 77);
                    assert_eq!(query, "track");
                    break;
                }
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await;
    assert!(event.is_ok(), "distributed search event timed out");

    let _ = session.next_event(Duration::from_secs(2)).await;
    let received = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let messages = searcher.received_messages();
            if let Some(PeerMessage::FileSearchResponse(resp)) = messages
                .iter()
                .find(|msg| matches!(msg, PeerMessage::FileSearchResponse(_)))
            {
                break resp.clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("timed out waiting for search response");
    assert_eq!(received.token, 77);
    assert_eq!(received.public_files.len(), 1);
}

#[tokio::test]
async fn unknown_server_message_code_is_ignored() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let server_task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let request = read_server_request(&mut stream)
            .await
            .expect("read request")
            .expect("request");
        assert!(matches!(request, ServerRequest::Login(_)));
        write_server_response(
            &mut stream,
            &ServerResponse::Login(LoginResponse::Accepted {
                motd: "mock".to_owned(),
                ip: Ipv4Addr::LOCALHOST,
                checksum: password_checksum("secret"),
                supporter: false,
            }),
        )
        .await
        .expect("login response");
        let mut unknown = 99_999u32.to_le_bytes().to_vec();
        unknown.extend_from_slice(&[0u8; 4]);
        write_raw_frame(&mut stream, &unknown)
            .await
            .expect("unknown frame");
        write_server_response(&mut stream, &ServerResponse::CantConnectToPeer { token: 5 })
            .await
            .expect("cant connect");
        let search = DistributedMessage::Search(DistributedSearch::new("dave", 5, "jazz"))
            .encode()
            .expect("encode");
        write_server_response(
            &mut stream,
            &ServerResponse::EmbeddedMessage {
                distrib_code: search[0],
                distrib_payload: search[1..].to_vec(),
            },
        )
        .await
        .expect("distributed search");
        while read_server_request(&mut stream)
            .await
            .ok()
            .flatten()
            .is_some()
        {}
    });

    let config = ClientConfig::new("alice", "secret", addr).with_listen_port(0);
    let mut session = Session::connect(config).await.expect("connect");
    let event = timeout(Duration::from_secs(2), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(SessionEvent::DistributedSearch { from, token, query }) => {
                    return (from, token, query);
                }
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("event timeout");
    assert_eq!(event, ("dave".to_owned(), 5, "jazz".to_owned()));
    drop(session);
    let _ = timeout(Duration::from_secs(2), server_task).await;
}

#[tokio::test]
async fn malformed_known_server_message_is_ignored() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let server_task = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let request = read_server_request(&mut stream)
            .await
            .expect("read request")
            .expect("request");
        assert!(matches!(request, ServerRequest::Login(_)));
        write_server_response(
            &mut stream,
            &ServerResponse::Login(LoginResponse::Accepted {
                motd: "mock".to_owned(),
                ip: Ipv4Addr::LOCALHOST,
                checksum: password_checksum("secret"),
                supporter: false,
            }),
        )
        .await
        .expect("login response");
        write_raw_frame(&mut stream, &[1, 0, 0, 0, 2])
            .await
            .expect("malformed frame");
        let search = DistributedMessage::Search(DistributedSearch::new("dave", 88, "track"))
            .encode()
            .expect("encode");
        write_server_response(
            &mut stream,
            &ServerResponse::EmbeddedMessage {
                distrib_code: search[0],
                distrib_payload: search[1..].to_vec(),
            },
        )
        .await
        .expect("distributed search");
        while read_server_request(&mut stream)
            .await
            .ok()
            .flatten()
            .is_some()
        {}
    });

    let config = ClientConfig::new("alice", "secret", addr).with_listen_port(0);
    let mut session = Session::connect(config).await.expect("connect");
    let event = timeout(Duration::from_secs(2), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(SessionEvent::DistributedSearch { from, token, query }) => {
                    return (from, token, query);
                }
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("event timeout");
    assert_eq!(event, ("dave".to_owned(), 88, "track".to_owned()));
    drop(session);
    let _ = timeout(Duration::from_secs(2), server_task).await;
}

#[tokio::test]
async fn cant_connect_to_peer_token_only_keeps_session_alive() {
    let server = MockServer::start(
        MockServerConfig::new()
            .with_user("alice", "secret")
            .with_connect_failure(),
    )
    .await
    .expect("mock server");
    let peer = MockPeer::start(
        MockPeerConfig::new("bob")
            .with_mode(PeerMode::Direct)
            .with_shares(test_shares().folders().to_vec()),
    )
    .await
    .expect("mock peer");
    server.register_peer(&peer);
    let closed = TcpListener::bind("127.0.0.1:0").await.expect("bound");
    let unreachable = closed.local_addr().expect("addr");
    drop(closed);
    server.register_peer_address("carol", unreachable);

    let config = ClientConfig::new("alice", "secret", server.addr())
        .with_listen_port(0)
        .with_shares(test_shares());
    let mut session = Session::connect(config).await.expect("connect");
    match session
        .next_event(Duration::from_secs(2))
        .await
        .expect("ready")
    {
        SessionEvent::Ready { .. } => {}
        other => panic!("unexpected first event: {other:?}"),
    }
    session
        .send_peer_message("carol", ConnectionType::Peer, PeerMessage::GetShareFileList)
        .await
        .expect("send peer message");
    let failed = timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_secs(1)).await {
                Ok(SessionEvent::PeerConnectFailed { username }) => return username,
                Ok(_) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("connect failure event timeout");
    assert_eq!(failed, "carol");

    let token = session.search("track").await.expect("search");
    let response = wait_for_search_result(&mut session, token).await;
    assert_eq!(response.username, "bob");
}
