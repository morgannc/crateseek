use crate::codec::{Reader, Writer};
use crate::error::ProtocolError;
use crate::server_response::EncodeResult;

pub const FILE_CODE_FILE: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAttribute {
    pub code: u32,
    pub value: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFile {
    pub path: String,
    pub size: u64,
    pub extension: String,
    pub attributes: Vec<FileAttribute>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareFolder {
    pub path: String,
    pub files: Vec<SharedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFileListResponse {
    pub public_folders: Vec<ShareFolder>,
    pub private_folders: Vec<ShareFolder>,
    pub unknown: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSearchResponse {
    pub username: String,
    pub token: u32,
    pub public_files: Vec<SharedFile>,
    pub slot_available: bool,
    pub upload_speed: u32,
    pub queued_uploads: u32,
    pub unknown: u32,
    pub private_files: Vec<SharedFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderContentsResponse {
    pub token: u32,
    pub folder_path: String,
    pub folders: Vec<ShareFolder>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Download = 0,
    Upload = 1,
}

impl TransferDirection {
    pub fn parse(value: u32) -> Result<Self, ProtocolError> {
        match value {
            0 => Ok(Self::Download),
            1 => Ok(Self::Upload),
            other => Err(ProtocolError::InvalidTransferDirection(other)),
        }
    }

    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserInfoResponse {
    pub description: String,
    pub picture: Option<Vec<u8>>,
    pub upload_slots: u32,
    pub queued_uploads: u32,
    pub slot_available: bool,
    pub upload_permission: Option<u32>,
}

pub(crate) fn write_shared_file(w: &mut Writer, file: &SharedFile) -> Result<(), ProtocolError> {
    w.write_u8(FILE_CODE_FILE);
    w.write_string(&file.path)?;
    w.write_u64(file.size);
    w.write_string(&file.extension)?;
    w.write_u32(file.attributes.len() as u32);
    for attr in &file.attributes {
        w.write_u32(attr.code);
        w.write_u32(attr.value);
    }
    Ok(())
}

pub(crate) fn read_shared_file(r: &mut Reader<'_>) -> Result<SharedFile, ProtocolError> {
    let code = r.read_u8()?;
    if code != FILE_CODE_FILE {
        return Err(ProtocolError::InvalidCount {
            kind: "shared file code",
            count: u32::from(code),
        });
    }
    let path = r.read_string()?;
    let size = r.read_u64()?;
    let extension = r.read_string()?;
    let attr_count = r.read_count("file attributes", 8)?;
    let mut attributes = Vec::new();
    for _ in 0..attr_count {
        attributes.push(FileAttribute {
            code: r.read_u32()?,
            value: r.read_u32()?,
        });
    }
    Ok(SharedFile {
        path,
        size,
        extension,
        attributes,
    })
}

pub(crate) fn write_shared_files(
    w: &mut Writer,
    files: &[SharedFile],
) -> Result<(), ProtocolError> {
    w.write_u32(files.len() as u32);
    for file in files {
        write_shared_file(w, file)?;
    }
    Ok(())
}

pub(crate) fn read_shared_files(r: &mut Reader<'_>) -> Result<Vec<SharedFile>, ProtocolError> {
    let count = r.read_count("files", 5)?;
    let mut files = Vec::new();
    for _ in 0..count {
        files.push(read_shared_file(r)?);
    }
    Ok(files)
}

pub(crate) fn write_folders(w: &mut Writer, folders: &[ShareFolder]) -> Result<(), ProtocolError> {
    w.write_u32(folders.len() as u32);
    for folder in folders {
        w.write_string(&folder.path)?;
        write_shared_files(w, &folder.files)?;
    }
    Ok(())
}

pub(crate) fn read_folders(r: &mut Reader<'_>) -> Result<Vec<ShareFolder>, ProtocolError> {
    let count = r.read_count("folders", 8)?;
    let mut folders = Vec::new();
    for _ in 0..count {
        let path = r.read_string()?;
        let files = read_shared_files(r)?;
        folders.push(ShareFolder { path, files });
    }
    Ok(folders)
}

impl SharedFileListResponse {
    pub fn encode_compressed(&self) -> EncodeResult {
        let mut w = Writer::new();
        write_folders(&mut w, &self.public_folders)?;
        w.write_u32(self.unknown);
        write_folders(&mut w, &self.private_folders)?;
        crate::codec::compress(&w.finish())
    }

    pub fn decode_compressed(data: &[u8]) -> Result<Self, ProtocolError> {
        let raw = crate::codec::decompress_bounded(data)?;
        let mut r = Reader::new(&raw);
        let public_folders = read_folders(&mut r)?;
        let mut unknown = 0;
        let mut private_folders = Vec::new();
        if r.remaining() > 0 {
            unknown = r.read_u32()?;
        }
        if r.remaining() > 0 {
            private_folders = read_folders(&mut r)?;
        }
        Ok(Self {
            public_folders,
            private_folders,
            unknown,
        })
    }
}

impl FileSearchResponse {
    pub fn encode_compressed(&self) -> EncodeResult {
        let mut w = Writer::new();
        w.write_string(&self.username)?;
        w.write_u32(self.token);
        write_shared_files(&mut w, &self.public_files)?;
        w.write_bool(self.slot_available);
        w.write_u32(self.upload_speed);
        w.write_u32(self.queued_uploads);
        w.write_u32(self.unknown);
        write_shared_files(&mut w, &self.private_files)?;
        crate::codec::compress(&w.finish())
    }

    pub fn decode_compressed(data: &[u8]) -> Result<Self, ProtocolError> {
        let raw = crate::codec::decompress_bounded(data)?;
        let mut r = Reader::new(&raw);
        let username = r.read_string()?;
        let token = r.read_u32()?;
        let public_files = read_shared_files(&mut r)?;
        let slot_available = r.read_bool()?;
        let upload_speed = r.read_u32()?;
        let queued_uploads = r.read_u32()?;
        if r.remaining() == 0 {
            return Ok(Self {
                username,
                token,
                public_files,
                slot_available,
                upload_speed,
                queued_uploads,
                unknown: 0,
                private_files: Vec::new(),
            });
        }
        let unknown = r.read_u32()?;
        let private_files = if r.remaining() > 0 {
            read_shared_files(&mut r)?
        } else {
            Vec::new()
        };
        Ok(Self {
            username,
            token,
            public_files,
            slot_available,
            upload_speed,
            queued_uploads,
            unknown,
            private_files,
        })
    }
}

impl FolderContentsResponse {
    pub fn encode_compressed(&self) -> EncodeResult {
        let mut w = Writer::new();
        w.write_u32(self.token);
        w.write_string(&self.folder_path)?;
        write_folders(&mut w, &self.folders)?;
        crate::codec::compress(&w.finish())
    }

    pub fn decode_compressed(data: &[u8]) -> Result<Self, ProtocolError> {
        let raw = crate::codec::decompress_bounded(data)?;
        let mut r = Reader::new(&raw);
        Ok(Self {
            token: r.read_u32()?,
            folder_path: r.read_string()?,
            folders: read_folders(&mut r)?,
        })
    }
}
