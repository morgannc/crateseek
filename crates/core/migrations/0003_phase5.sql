CREATE TABLE IF NOT EXISTS track_analysis (
    file_hash TEXT PRIMARY KEY NOT NULL,
    bpm REAL,
    bpm_source TEXT,
    bpm_confidence REAL,
    key_name TEXT,
    key_camelot TEXT,
    key_source TEXT,
    key_confidence REAL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS track_files (
    local_path TEXT PRIMARY KEY NOT NULL,
    file_hash TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_track_files_file_hash ON track_files(file_hash);
