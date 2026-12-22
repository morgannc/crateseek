use crateseek_core::{ClientConfig, CoreError, Session, SessionEvent};
use crateseek_protocol::{
    DistributedMessage, DistributedSearch, LoginResponse, ServerResponse, password_checksum,
    read_server_request, write_raw_frame, write_server_response,
};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

async fn accept_and_login(listener: TcpListener) -> TcpStream {
    let (mut stream, _) = listener.accept().await.expect("accept");
    let request = read_server_request(&mut stream)
        .await
        .expect("read request")
        .expect("request");
    assert!(matches!(
        request,
        crateseek_protocol::ServerRequest::Login(_)
    ));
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
    stream
}

fn frame_bytes(msg: &ServerResponse) -> Vec<u8> {
    let body = msg.encode().expect("encode");
    let mut frame = u32::try_from(body.len())
        .expect("frame length")
        .to_le_bytes()
        .to_vec();
    frame.extend_from_slice(&body);
    frame
}

#[tokio::test]
async fn partial_server_frame_does_not_desync_stream() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let server_task = tokio::spawn(async move {
        let mut stream = accept_and_login(listener).await;
        let privileges = frame_bytes(&ServerResponse::CheckPrivileges { seconds: 300 });
        stream
            .write_all(&privileges[..2])
            .await
            .expect("partial frame");
        stream.flush().await.expect("flush");
        sleep(Duration::from_millis(150)).await;
        stream
            .write_all(&privileges[2..])
            .await
            .expect("frame remainder");
        let relogged = frame_bytes(&ServerResponse::Relogged);
        stream.write_all(&relogged).await.expect("relogged frame");
        stream.flush().await.expect("flush");
        while read_server_request(&mut stream)
            .await
            .ok()
            .flatten()
            .is_some()
        {}
    });

    let config = ClientConfig::new("alice", "secret", addr).with_listen_port(0);
    let mut session = Session::connect(config).await.expect("connect");
    match session
        .next_event(Duration::from_secs(2))
        .await
        .expect("ready")
    {
        SessionEvent::Ready { .. } => {}
        other => panic!("unexpected first event: {other:?}"),
    }

    let mut saw_timeout = false;
    let result = timeout(Duration::from_secs(5), async {
        loop {
            match session.next_event(Duration::from_millis(20)).await {
                Ok(event) => panic!("unexpected event: {event:?}"),
                Err(CoreError::Timeout(_)) => saw_timeout = true,
                Err(err) => return err,
            }
        }
    })
    .await
    .expect("timed out waiting for relogged");
    assert!(matches!(result, CoreError::LoggedInElsewhere));
    assert!(saw_timeout, "client did not poll across partial frame");
    drop(session);
    let _ = timeout(Duration::from_secs(2), server_task).await;
}

#[tokio::test]
async fn unknown_code_then_later_valid_response_is_delivered() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let server_task = tokio::spawn(async move {
        let mut stream = accept_and_login(listener).await;
        let mut unknown = 99_999u32.to_le_bytes().to_vec();
        unknown.extend_from_slice(&[0u8; 4]);
        write_raw_frame(&mut stream, &unknown)
            .await
            .expect("unknown frame");
        let search = DistributedMessage::Search(DistributedSearch::new("dave", 42, "jazz"))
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
            match session.next_event(Duration::from_millis(50)).await {
                Ok(SessionEvent::DistributedSearch { from, token, query }) => {
                    return (from, token, query);
                }
                Ok(_) => continue,
                Err(CoreError::Timeout(_)) => continue,
                Err(err) => panic!("session error: {err}"),
            }
        }
    })
    .await
    .expect("event timeout");
    assert_eq!(event, ("dave".to_owned(), 42, "jazz".to_owned()));
    drop(session);
    let _ = timeout(Duration::from_secs(2), server_task).await;
}

#[tokio::test]
async fn server_eof_yields_server_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let addr = listener.local_addr().expect("addr");
    let server_task = tokio::spawn(async move {
        let mut stream = accept_and_login(listener).await;
        for _ in 0..5 {
            if read_server_request(&mut stream)
                .await
                .expect("read request")
                .is_none()
            {
                break;
            }
        }
        drop(stream);
    });

    let config = ClientConfig::new("alice", "secret", addr).with_listen_port(0);
    let mut session = Session::connect(config).await.expect("connect");
    match session
        .next_event(Duration::from_secs(2))
        .await
        .expect("ready")
    {
        SessionEvent::Ready { .. } => {}
        other => panic!("unexpected first event: {other:?}"),
    }
    let error = timeout(
        Duration::from_secs(2),
        session.next_event(Duration::from_secs(2)),
    )
    .await
    .expect("timeout waiting for server closed")
    .expect_err("expected server closed");
    assert!(matches!(error, CoreError::ServerClosed));
    drop(session);
    let _ = timeout(Duration::from_secs(2), server_task).await;
}
