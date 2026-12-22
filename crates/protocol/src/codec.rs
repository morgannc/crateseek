use crate::error::ProtocolError;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};

pub const MAX_FRAME_SIZE: usize = 8 * 1024 * 1024;
pub const MAX_DECOMPRESSED_SIZE: usize = 64 * 1024 * 1024;
pub const MAX_STRING_SIZE: usize = 1024 * 1024;
pub const MAX_BYTES_SIZE: usize = 8 * 1024 * 1024;
pub const MAX_COLLECTION_ITEMS: usize = 1_000_000;
pub const ZLIB_LEVEL: u32 = 4;

pub type CodecResult<T> = Result<T, ProtocolError>;

pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn take(&mut self, len: usize) -> CodecResult<&'a [u8]> {
        if self.remaining() < len {
            return Err(ProtocolError::UnexpectedEof);
        }
        let out = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(out)
    }

    pub fn read_u8(&mut self) -> CodecResult<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn read_u16(&mut self) -> CodecResult<u16> {
        let bytes: [u8; 2] = self
            .take(2)?
            .try_into()
            .map_err(|_| ProtocolError::UnexpectedEof)?;
        Ok(u16::from_le_bytes(bytes))
    }

    pub fn read_u32(&mut self) -> CodecResult<u32> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| ProtocolError::UnexpectedEof)?;
        Ok(u32::from_le_bytes(bytes))
    }

    pub fn read_i32(&mut self) -> CodecResult<i32> {
        Ok(self.read_u32()? as i32)
    }

    pub fn read_u64(&mut self) -> CodecResult<u64> {
        let bytes: [u8; 8] = self
            .take(8)?
            .try_into()
            .map_err(|_| ProtocolError::UnexpectedEof)?;
        Ok(u64::from_le_bytes(bytes))
    }

    pub fn read_bool(&mut self) -> CodecResult<bool> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ProtocolError::InvalidBool(other)),
        }
    }

    pub fn read_bytes(&mut self) -> CodecResult<Vec<u8>> {
        let len = self.read_u32()?;
        let len = self.checked_len(len, MAX_BYTES_SIZE)?;
        Ok(self.take(len)?.to_vec())
    }

    pub fn read_rest(&mut self) -> Vec<u8> {
        let out = self.data[self.pos..].to_vec();
        self.pos = self.data.len();
        out
    }

    pub fn read_string(&mut self) -> CodecResult<String> {
        let len = self.read_u32()?;
        let len = self.checked_len(len, MAX_STRING_SIZE)?;
        let bytes = self.take(len)?;
        Ok(match std::str::from_utf8(bytes) {
            Ok(s) => s.to_owned(),
            Err(_) => bytes.iter().map(|b| char::from(*b)).collect(),
        })
    }

    pub fn read_count(&mut self, kind: &'static str, min_item_bytes: usize) -> CodecResult<u32> {
        let count = self.read_u32()?;
        let count_usize =
            usize::try_from(count).map_err(|_| ProtocolError::InvalidCount { kind, count })?;
        if count_usize > MAX_COLLECTION_ITEMS {
            return Err(ProtocolError::InvalidCount { kind, count });
        }
        if min_item_bytes > 0 && count_usize.saturating_mul(min_item_bytes) > self.remaining() {
            return Err(ProtocolError::InvalidCount { kind, count });
        }
        Ok(count)
    }

    fn checked_len(&self, len: u32, max: usize) -> CodecResult<usize> {
        let len_usize = usize::try_from(len).map_err(|_| ProtocolError::InvalidLength(len))?;
        if len_usize > max {
            return Err(ProtocolError::FieldTooLarge {
                actual: len_usize,
                max,
            });
        }
        if len_usize > self.remaining() {
            return Err(ProtocolError::UnexpectedEof);
        }
        Ok(len_usize)
    }
}

pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn with_code_u32(code: u32) -> Self {
        let mut w = Self::new();
        w.write_u32(code);
        w
    }

    pub fn write_u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_i32(&mut self, value: i32) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    pub fn write_bytes(&mut self, value: &[u8]) -> CodecResult<()> {
        if value.len() > MAX_BYTES_SIZE {
            return Err(ProtocolError::FieldTooLarge {
                actual: value.len(),
                max: MAX_BYTES_SIZE,
            });
        }
        let len = u32::try_from(value.len()).map_err(|_| ProtocolError::FieldTooLarge {
            actual: value.len(),
            max: MAX_BYTES_SIZE,
        })?;
        self.write_u32(len);
        self.buf.extend_from_slice(value);
        Ok(())
    }

    pub fn write_string(&mut self, value: &str) -> CodecResult<()> {
        if value.len() > MAX_STRING_SIZE {
            return Err(ProtocolError::FieldTooLarge {
                actual: value.len(),
                max: MAX_STRING_SIZE,
            });
        }
        let len = u32::try_from(value.len()).map_err(|_| ProtocolError::FieldTooLarge {
            actual: value.len(),
            max: MAX_STRING_SIZE,
        })?;
        self.write_u32(len);
        self.buf.extend_from_slice(value.as_bytes());
        Ok(())
    }

    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn finish(self) -> Vec<u8> {
        self.buf
    }
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

pub fn decompress_bounded(data: &[u8]) -> CodecResult<Vec<u8>> {
    let decoder = ZlibDecoder::new(data);
    let mut limited = decoder.take((MAX_DECOMPRESSED_SIZE as u64) + 1);
    let mut out = Vec::new();
    limited
        .read_to_end(&mut out)
        .map_err(|err| ProtocolError::Compression(err.to_string()))?;
    if out.len() > MAX_DECOMPRESSED_SIZE {
        return Err(ProtocolError::DecompressedTooLarge {
            max: MAX_DECOMPRESSED_SIZE,
        });
    }
    Ok(out)
}

pub fn compress(data: &[u8]) -> CodecResult<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(ZLIB_LEVEL));
    encoder
        .write_all(data)
        .map_err(|err| ProtocolError::Compression(err.to_string()))?;
    encoder
        .finish()
        .map_err(|err| ProtocolError::Compression(err.to_string()))
}
