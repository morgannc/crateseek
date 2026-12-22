use crate::codec::{Reader, Writer};
use crate::error::ProtocolError;
use std::net::Ipv4Addr;

pub type EncodeResult = Result<Vec<u8>, ProtocolError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectionType {
    Peer,
    File,
    Distributed,
}

impl ConnectionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Peer => "P",
            Self::File => "F",
            Self::Distributed => "D",
        }
    }

    pub fn parse(value: &str) -> Result<Self, ProtocolError> {
        match value {
            "P" => Ok(Self::Peer),
            "F" => Ok(Self::File),
            "D" => Ok(Self::Distributed),
            other => Err(ProtocolError::InvalidConnectionType(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginResponse {
    Accepted {
        motd: String,
        ip: Ipv4Addr,
        checksum: String,
        supporter: bool,
    },
    Rejected {
        reason: String,
        detail: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerAddress {
    pub username: String,
    pub ip: Ipv4Addr,
    pub port: u32,
    pub obfuscation_type: u32,
    pub obfuscated_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectToPeerResponse {
    pub username: String,
    pub connection_type: ConnectionType,
    pub ip: Ipv4Addr,
    pub port: u32,
    pub token: u32,
    pub privileged: bool,
    pub obfuscation_type: u32,
    pub obfuscated_port: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentCandidate {
    pub username: String,
    pub ip: Ipv4Addr,
    pub port: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerResponse {
    Login(LoginResponse),
    PeerAddress(PeerAddress),
    ConnectToPeer(ConnectToPeerResponse),
    SearchRequest {
        username: String,
        token: u32,
        query: String,
    },
    Relogged,
    EmbeddedMessage {
        distrib_code: u8,
        distrib_payload: Vec<u8>,
    },
    PossibleParents(Vec<ParentCandidate>),
    CantConnectToPeer {
        token: u32,
        username: String,
    },
    CheckPrivileges {
        seconds: u32,
    },
}

fn write_ip(w: &mut Writer, ip: Ipv4Addr) {
    w.write_u32(u32::from(ip));
}

fn read_ip(r: &mut Reader<'_>) -> Result<Ipv4Addr, ProtocolError> {
    Ok(Ipv4Addr::from(r.read_u32()?))
}

impl ServerResponse {
    pub fn encode(&self) -> EncodeResult {
        let mut w = Writer::new();
        match self {
            Self::Login(resp) => {
                w.write_u32(1);
                match resp {
                    LoginResponse::Accepted {
                        motd,
                        ip,
                        checksum,
                        supporter,
                    } => {
                        w.write_bool(true);
                        w.write_string(motd)?;
                        write_ip(&mut w, *ip);
                        w.write_string(checksum)?;
                        w.write_bool(*supporter);
                    }
                    LoginResponse::Rejected { reason, detail } => {
                        w.write_bool(false);
                        w.write_string(reason)?;
                        if let Some(detail) = detail {
                            w.write_string(detail)?;
                        }
                    }
                }
            }
            Self::PeerAddress(addr) => {
                w.write_u32(3);
                w.write_string(&addr.username)?;
                write_ip(&mut w, addr.ip);
                w.write_u32(addr.port);
                w.write_u32(addr.obfuscation_type);
                w.write_u16(addr.obfuscated_port);
            }
            Self::ConnectToPeer(conn) => {
                w.write_u32(18);
                w.write_string(&conn.username)?;
                w.write_string(conn.connection_type.as_str())?;
                write_ip(&mut w, conn.ip);
                w.write_u32(conn.port);
                w.write_u32(conn.token);
                w.write_bool(conn.privileged);
                w.write_u32(conn.obfuscation_type);
                w.write_u32(conn.obfuscated_port);
            }
            Self::SearchRequest {
                username,
                token,
                query,
            } => {
                w.write_u32(26);
                w.write_string(username)?;
                w.write_u32(*token);
                w.write_string(query)?;
            }
            Self::Relogged => w.write_u32(41),
            Self::EmbeddedMessage {
                distrib_code,
                distrib_payload,
            } => {
                w.write_u32(93);
                w.write_u8(*distrib_code);
                w.write_raw(distrib_payload);
            }
            Self::PossibleParents(candidates) => {
                w.write_u32(102);
                w.write_u32(candidates.len() as u32);
                for candidate in candidates {
                    w.write_string(&candidate.username)?;
                    write_ip(&mut w, candidate.ip);
                    w.write_u32(candidate.port);
                }
            }
            Self::CantConnectToPeer { token, username } => {
                w.write_u32(1001);
                w.write_u32(*token);
                w.write_string(username)?;
            }
            Self::CheckPrivileges { seconds } => {
                w.write_u32(92);
                w.write_u32(*seconds);
            }
        }
        Ok(w.finish())
    }

    pub fn decode(body: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = Reader::new(body);
        let code = r.read_u32()?;
        let kind = "server response";
        match code {
            1 => {
                if r.read_bool()? {
                    let motd = r.read_string()?;
                    let ip = read_ip(&mut r)?;
                    let checksum = r.read_string()?;
                    let supporter = r.read_bool()?;
                    Ok(Self::Login(LoginResponse::Accepted {
                        motd,
                        ip,
                        checksum,
                        supporter,
                    }))
                } else {
                    let reason = r.read_string()?;
                    let detail = if r.remaining() > 0 {
                        Some(r.read_string()?)
                    } else {
                        None
                    };
                    Ok(Self::Login(LoginResponse::Rejected { reason, detail }))
                }
            }
            3 => Ok(Self::PeerAddress(PeerAddress {
                username: r.read_string()?,
                ip: read_ip(&mut r)?,
                port: r.read_u32()?,
                obfuscation_type: r.read_u32()?,
                obfuscated_port: r.read_u16()?,
            })),
            18 => {
                let username = r.read_string()?;
                let connection_type = ConnectionType::parse(&r.read_string()?)?;
                Ok(Self::ConnectToPeer(ConnectToPeerResponse {
                    username,
                    connection_type,
                    ip: read_ip(&mut r)?,
                    port: r.read_u32()?,
                    token: r.read_u32()?,
                    privileged: r.read_bool()?,
                    obfuscation_type: r.read_u32()?,
                    obfuscated_port: r.read_u32()?,
                }))
            }
            26 => Ok(Self::SearchRequest {
                username: r.read_string()?,
                token: r.read_u32()?,
                query: r.read_string()?,
            }),
            41 => Ok(Self::Relogged),
            92 => Ok(Self::CheckPrivileges {
                seconds: r.read_u32()?,
            }),
            93 => {
                let distrib_code = r.read_u8()?;
                let distrib_payload = r.read_rest();
                Ok(Self::EmbeddedMessage {
                    distrib_code,
                    distrib_payload,
                })
            }
            102 => {
                let count = r.read_count("possible parents", 8)?;
                let mut candidates = Vec::new();
                for _ in 0..count {
                    candidates.push(ParentCandidate {
                        username: r.read_string()?,
                        ip: read_ip(&mut r)?,
                        port: r.read_u32()?,
                    });
                }
                Ok(Self::PossibleParents(candidates))
            }
            1001 => Ok(Self::CantConnectToPeer {
                token: r.read_u32()?,
                username: r.read_string()?,
            }),
            other => Err(ProtocolError::UnknownCode { kind, code: other }),
        }
    }
}
