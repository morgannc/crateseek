mod support;
use crateseek_protocol::*;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use proptest::prelude::*;
use std::io::Write;
use std::net::Ipv4Addr;
use support::*;
use tokio::io::AsyncWriteExt;

#[test]
fn roundtrip_server_requests() {
    for msg in server_requests() {
        let encoded = msg.encode().expect("encode");
        let decoded = ServerRequest::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_server_responses() {
    for msg in server_responses() {
        let encoded = msg.encode().expect("encode");
        let decoded = ServerResponse::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn cant_connect_to_peer_decodes_token_only() {
    let mut payload = 1001u32.to_le_bytes().to_vec();
    payload.extend_from_slice(&0x1122_3344u32.to_le_bytes());
    let decoded = ServerResponse::decode(&payload).expect("decode");
    assert_eq!(
        decoded,
        ServerResponse::CantConnectToPeer { token: 0x1122_3344 }
    );
    assert_eq!(decoded.encode().expect("encode"), payload);
}

#[test]
fn cant_connect_to_peer_request_encodes_token_and_username() {
    let msg = ServerRequest::CantConnectToPeer {
        token: 0x1122_3344,
        username: "bob".to_owned(),
    };
    let encoded = msg.encode().expect("encode");
    let mut expected = 1001u32.to_le_bytes().to_vec();
    expected.extend_from_slice(&0x1122_3344u32.to_le_bytes());
    expected.extend_from_slice(&3u32.to_le_bytes());
    expected.extend_from_slice(b"bob");
    assert_eq!(encoded, expected);
    assert_eq!(ServerRequest::decode(&encoded).expect("decode"), msg);
}

#[test]
fn roundtrip_peer_messages() {
    for msg in peer_messages() {
        let encoded = msg.encode().expect("encode");
        let decoded = PeerMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_peer_init_messages() {
    for msg in peer_init_messages() {
        let encoded = msg.encode().expect("encode");
        let decoded = PeerInitMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_distributed_messages() {
    for msg in distributed_messages() {
        let encoded = msg.encode().expect("encode");
        let decoded = DistributedMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_file_messages() {
    let init = FileTransferInit { token: 77 };
    assert_eq!(
        FileTransferInit::decode(&init.encode()).expect("decode"),
        init
    );
    let offset = FileOffset { offset: 4096 };
    assert_eq!(
        FileOffset::decode(&offset.encode()).expect("decode"),
        offset
    );
}

#[test]
fn truncated_messages_are_rejected() {
    type Rejector = fn(&[u8]) -> bool;
    let cases: Vec<(&str, Vec<u8>, Rejector)> = vec![
        ("server", server_requests()[0].encode().unwrap(), |b| {
            ServerRequest::decode(b).is_err()
        }),
        ("response", server_responses()[0].encode().unwrap(), |b| {
            ServerResponse::decode(b).is_err()
        }),
        ("peer", peer_messages()[2].encode().unwrap(), |b| {
            PeerMessage::decode(b).is_err()
        }),
        (
            "distributed",
            distributed_messages()[1].encode().unwrap(),
            |b| DistributedMessage::decode(b).is_err(),
        ),
    ];
    for (name, encoded, rejects) in cases {
        for len in 0..encoded.len() {
            assert!(
                rejects(&encoded[..len]),
                "{name} accepted truncated prefix of length {len}"
            );
        }
    }
}

#[test]
fn malformed_fields_are_rejected() {
    assert!(matches!(
        ServerRequest::decode(&[3, 0, 0, 0, 16, 0, 0, 0]),
        Err(ProtocolError::UnexpectedEof)
    ));
    assert!(matches!(
        ServerRequest::decode(&[3, 0, 0, 0, 255, 255, 255, 255]),
        Err(ProtocolError::FieldTooLarge { .. })
    ));
    assert!(PeerMessage::decode(&[9, 0, 0, 0, 0, 1, 2, 3]).is_err());
    assert!(PeerMessage::decode(&[9, 0, 0, 0, 0xFF, 0xFF, 0, 0]).is_err());
    assert!(matches!(
        DistributedMessage::decode(&[3, 0, 0, 0, 0, 0, 0, 0]),
        Err(ProtocolError::InvalidDistributedIdentifier(0))
    ));
    assert!(matches!(
        PeerInitMessage::decode(&[2, 0, 0, 0]),
        Err(ProtocolError::UnknownCode { .. })
    ));
    assert!(matches!(
        FileOffset::decode(&[1, 2, 3]),
        Err(ProtocolError::InvalidFrameLength(3))
    ));
}

#[tokio::test]
async fn framing_rejects_oversized_and_handles_eof() {
    let (mut client, mut server) = tokio::io::duplex(64);
    let oversized = ((MAX_FRAME_SIZE as u32) + 1).to_le_bytes();
    client.write_all(&oversized).await.unwrap();
    let err = read_raw_frame(&mut server, 1).await.unwrap_err();
    assert!(matches!(err, ProtocolError::FrameTooLarge { .. }));

    let (mut client, mut server) = tokio::io::duplex(64);
    client.shutdown().await.unwrap();
    assert!(read_server_response(&mut server).await.unwrap().is_none());
}

#[tokio::test]
async fn framing_rejects_oversized_write() {
    let body = vec![0u8; MAX_FRAME_SIZE + 1];
    let mut out = Vec::new();
    let err = write_raw_frame(&mut out, &body).await.unwrap_err();
    assert!(matches!(
        err,
        ProtocolError::FrameTooLarge { actual, max }
            if actual == MAX_FRAME_SIZE + 1 && max == MAX_FRAME_SIZE
    ));
    assert!(out.is_empty());
}

#[tokio::test]
async fn framing_roundtrip_stream() {
    let (mut client, mut server) = tokio::io::duplex(4096);
    let msg = ServerRequest::FileSearch {
        token: 1,
        query: "test".to_owned(),
    };
    let sent = msg.clone();
    let writer = tokio::spawn(async move {
        write_server_request(&mut client, &sent).await.unwrap();
        client.shutdown().await.unwrap();
    });
    let received = read_server_request(&mut server).await.unwrap();
    writer.await.unwrap();
    assert_eq!(received, Some(msg));
}

fn push_string(buf: &mut Vec<u8>, value: &str) {
    buf.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buf.extend_from_slice(value.as_bytes());
}

fn compressed_bomb(code: u32) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    let chunk = vec![0u8; 1024 * 1024];
    let mut remaining = MAX_DECOMPRESSED_SIZE + 1;
    while remaining > 0 {
        let len = remaining.min(chunk.len());
        encoder.write_all(&chunk[..len]).expect("compress");
        remaining -= len;
    }
    let compressed = encoder.finish().expect("finish");
    let mut body = code.to_le_bytes().to_vec();
    body.extend_from_slice(&compressed);
    body
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = ServerRequest::decode(&data);
        let _ = ServerResponse::decode(&data);
        let _ = PeerMessage::decode(&data);
        let _ = PeerInitMessage::decode(&data);
        let _ = DistributedMessage::decode(&data);
        let _ = FileTransferInit::decode(&data);
        let _ = FileOffset::decode(&data);
    }

    #[test]
    fn truncated_representative_messages_are_rejected(cut in any::<usize>()) {
        for (name, encoded, rejects) in truncation_cases() {
            let len = cut % encoded.len();
            prop_assert!(rejects(&encoded[..len]), "{} accepted prefix {}", name, len);
        }
    }

    #[test]
    fn truncated_login_requests_are_rejected(user in "[a-z]{1,20}", pass in "[a-z]{1,20}", cut in 0usize..200) {
        let encoded = ServerRequest::Login(LoginRequest::new(user, pass)).encode().unwrap();
        let len = cut.min(encoded.len().saturating_sub(1));
        prop_assert!(ServerRequest::decode(&encoded[..len]).is_err());
    }

    #[test]
    fn unknown_codes_are_rejected(code in 100002u32..u32::MAX) {
        let mut body = code.to_le_bytes().to_vec();
        body.extend_from_slice(&[0u8; 16]);
        prop_assert!(ServerResponse::decode(&body).is_err());
        prop_assert!(ServerRequest::decode(&body).is_err());
    }

    #[test]
    fn invalid_bools_are_rejected(value in 2u8..=255) {
        let mut body = ServerResponse::encode(&ServerResponse::Login(LoginResponse::Accepted {
            motd: String::new(),
            ip: Ipv4Addr::LOCALHOST,
            checksum: String::new(),
            supporter: false,
        })).unwrap();
        body[4] = value;
        prop_assert!(ServerResponse::decode(&body).is_err());
    }

    #[test]
    fn malformed_dynamic_fields_are_rejected(
        direction in 2u32..=u32::MAX,
        identifier in any::<u32>(),
        user in "[a-z]{0,12}",
        pass in "[a-z]{0,12}",
        checksum in "[a-z]{1,8}",
        connection_type in "[A-Za-z0-9]{0,8}",
        bool_value in 2u8..=255,
    ) {
        let mut body = 40u32.to_le_bytes().to_vec();
        body.extend_from_slice(&direction.to_le_bytes());
        let result = PeerMessage::decode(&body);
        prop_assert!(matches!(result, Err(ProtocolError::InvalidTransferDirection(_))));

        prop_assume!(identifier != 49);
        let mut body = vec![3];
        body.extend_from_slice(&identifier.to_le_bytes());
        let result = DistributedMessage::decode(&body);
        prop_assert!(matches!(result, Err(ProtocolError::InvalidDistributedIdentifier(_))));

        let mut body = vec![1, 0, 0, 0];
        push_string(&mut body, &user);
        push_string(&mut body, &pass);
        body.extend_from_slice(&177u32.to_le_bytes());
        push_string(&mut body, &checksum);
        body.extend_from_slice(&0u32.to_le_bytes());
        let result = ServerRequest::decode(&body);
        prop_assert!(matches!(result, Err(ProtocolError::InvalidChecksum)));

        prop_assume!(!matches!(connection_type.as_str(), "P" | "F" | "D"));
        let mut body = vec![1];
        push_string(&mut body, "alice");
        push_string(&mut body, &connection_type);
        body.extend_from_slice(&0u32.to_le_bytes());
        let result = PeerInitMessage::decode(&body);
        prop_assert!(matches!(result, Err(ProtocolError::InvalidConnectionType(_))));

        let mut body = 16u32.to_le_bytes().to_vec();
        push_string(&mut body, "");
        body.push(bool_value);
        let result = PeerMessage::decode(&body);
        prop_assert!(matches!(result, Err(ProtocolError::InvalidBool(_))));
    }

    #[test]
    fn oversized_frame_lengths_are_rejected(len in (MAX_FRAME_SIZE as u32 + 1)..=u32::MAX) {
        let data = len.to_le_bytes();
        let mut slice: &[u8] = &data;
        let fut = read_raw_frame(&mut slice, 1);
        let result = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(fut);
        prop_assert!(result.is_err());
    }

    #[test]
    fn oversized_string_fields_are_rejected(
        len in (MAX_STRING_SIZE as u32 + 1)..=u32::MAX,
        target in 0usize..5,
    ) {
        let result = match target {
            0 => {
                let mut body = vec![3, 0, 0, 0];
                body.extend_from_slice(&len.to_le_bytes());
                ServerRequest::decode(&body).map(|_| ())
            }
            1 => {
                let mut body = 43u32.to_le_bytes().to_vec();
                body.extend_from_slice(&len.to_le_bytes());
                PeerMessage::decode(&body).map(|_| ())
            }
            2 => {
                let mut body = vec![3, 0, 0, 0];
                body.extend_from_slice(&len.to_le_bytes());
                ServerResponse::decode(&body).map(|_| ())
            }
            3 => {
                let mut body = vec![5];
                body.extend_from_slice(&len.to_le_bytes());
                DistributedMessage::decode(&body).map(|_| ())
            }
            _ => {
                let mut body = vec![1];
                body.extend_from_slice(&len.to_le_bytes());
                PeerInitMessage::decode(&body).map(|_| ())
            }
        };
        let too_large = matches!(result, Err(ProtocolError::FieldTooLarge { .. }));
        prop_assert!(too_large);
    }

    #[test]
    fn oversized_byte_fields_are_rejected(len in (MAX_BYTES_SIZE as u32 + 1)..=u32::MAX) {
        let mut body = 16u32.to_le_bytes().to_vec();
        push_string(&mut body, "");
        body.push(1);
        body.extend_from_slice(&len.to_le_bytes());
        let result = PeerMessage::decode(&body);
        let too_large = matches!(result, Err(ProtocolError::FieldTooLarge { .. }));
        prop_assert!(too_large);
    }

    #[test]
    fn malicious_counts_are_rejected(count in 1_000_001u32..=u32::MAX) {
        let mut body = vec![102, 0, 0, 0];
        body.extend_from_slice(&count.to_le_bytes());
        let result = ServerResponse::decode(&body);
        prop_assert!(result.is_err());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3))]

    #[test]
    fn compressed_payloads_over_cap_are_rejected(
        code in prop_oneof![Just(5u32), Just(9u32), Just(37u32)],
    ) {
        let body = compressed_bomb(code);
        let result = PeerMessage::decode(&body);
        let too_large = matches!(
            result,
            Err(ProtocolError::DecompressedTooLarge { max }) if max == MAX_DECOMPRESSED_SIZE
        );
        prop_assert!(too_large);
    }
}
