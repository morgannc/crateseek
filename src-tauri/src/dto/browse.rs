use crateseek_core::{ScanReport, SharedFileRow};
use crateseek_protocol::{FileAttribute, ShareFolder, SharedFile};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FileDto {
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
    pub format: Option<String>,
    pub bitrate: Option<u32>,
    pub duration: Option<u32>,
}

impl From<SharedFile> for FileDto {
    fn from(value: SharedFile) -> Self {
        let bitrate = attribute(&value.attributes, 0);
        let duration = attribute(&value.attributes, 1);
        let format = extension_from_path(&value.path).or_else(|| {
            (!value.extension.is_empty()).then(|| value.extension.to_ascii_lowercase())
        });
        Self {
            path: value.path,
            size: value.size,
            format,
            bitrate,
            duration,
        }
    }
}

fn attribute(attributes: &[FileAttribute], code: u32) -> Option<u32> {
    attributes
        .iter()
        .find(|attribute| attribute.code == code)
        .map(|attribute| attribute.value)
}

fn extension_from_path(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let (_, extension) = name.rsplit_once('.')?;
    if extension.is_empty() {
        None
    } else {
        Some(extension.to_ascii_lowercase())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FolderDto {
    pub path: String,
    pub files: Vec<FileDto>,
}

impl From<ShareFolder> for FolderDto {
    fn from(value: ShareFolder) -> Self {
        Self {
            path: value.path,
            files: value.files.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ShareFileDto {
    pub path: String,
    pub folder: String,
    #[ts(type = "number")]
    pub size: u64,
    pub format: Option<String>,
    pub bitrate: Option<u32>,
    pub duration: Option<u32>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

impl From<SharedFileRow> for ShareFileDto {
    fn from(value: SharedFileRow) -> Self {
        Self {
            path: value.path,
            folder: value.folder,
            size: u64::try_from(value.size).unwrap_or(0),
            format: value.format,
            bitrate: value.bitrate,
            duration: value
                .duration
                .and_then(|seconds| u32::try_from(seconds).ok()),
            title: value.title,
            artist: value.artist,
            album: value.album,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ScanReportDto {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
}

impl From<ScanReport> for ScanReportDto {
    fn from(value: ScanReport) -> Self {
        Self {
            total: value.total,
            added: value.added,
            updated: value.updated,
            removed: value.removed,
            unchanged: value.unchanged,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct DownloadFileInput {
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
}
