use anyhow::Result;
use rusqlite::Connection;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct SourceRow {
    pub id: i64,
    pub path: String,
    pub original_path: String,
    pub sha256: String,
    pub sample_rate: i64,
    pub duration_ms: i64,
    pub video_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SpeakerRow {
    pub id: i64,
    pub label: String,
    pub ref_wav_path: Option<String>,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        Ok(Db { conn })
    }

    pub fn list_sources(&self) -> Result<Vec<SourceRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, original_path, sha256, sample_rate, duration_ms, created_at, video_path FROM sources")?;
        let rows = stmt.query_map([], |row| {
            Ok(SourceRow {
                id: row.get(0)?,
                path: row.get(1)?,
                original_path: row.get(2)?,
                sha256: row.get(3)?,
                sample_rate: row.get(4)?,
                duration_ms: row.get(5)?,
                video_path: row.get(7)?,
            })
        })?;
        let mut sources = Vec::new();
        for row in rows {
            sources.push(row?);
        }
        Ok(sources)
    }

    pub fn get_source(&self, source_id: i64) -> Result<Option<SourceRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, original_path, sha256, sample_rate, duration_ms, created_at, video_path FROM sources WHERE id = ?1")?;
        let mut rows = stmt.query_map([source_id], |row| {
            Ok(SourceRow {
                id: row.get(0)?,
                path: row.get(1)?,
                original_path: row.get(2)?,
                sha256: row.get(3)?,
                sample_rate: row.get(4)?,
                duration_ms: row.get(5)?,
                video_path: row.get(7)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn source_exists(&self, source_id: i64) -> Result<bool> {
        let mut stmt = self
            .conn
            .prepare("SELECT COUNT(*) FROM sources WHERE id = ?1")?;
        let count: i64 = stmt.query_row([source_id], |row| row.get(0))?;
        Ok(count > 0)
    }

    pub fn list_speakers(&self) -> Result<Vec<SpeakerRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, ref_wav_path FROM speakers")?;
        let rows = stmt.query_map([], |row| {
            Ok(SpeakerRow {
                id: row.get(0)?,
                label: row.get(1)?,
                ref_wav_path: row.get(2)?,
            })
        })?;
        let mut speakers = Vec::new();
        for row in rows {
            speakers.push(row?);
        }
        Ok(speakers)
    }

    pub fn get_speaker(&self, speaker_id: i64) -> Result<Option<SpeakerRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, ref_wav_path FROM speakers WHERE id = ?1")?;
        let mut rows = stmt.query_map([speaker_id], |row| {
            Ok(SpeakerRow {
                id: row.get(0)?,
                label: row.get(1)?,
                ref_wav_path: row.get(2)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn get_speaker_by_label(&self, label: &str) -> Result<Option<SpeakerRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, ref_wav_path FROM speakers WHERE label = ?1")?;
        let mut rows = stmt.query_map([label], |row| {
            Ok(SpeakerRow {
                id: row.get(0)?,
                label: row.get(1)?,
                ref_wav_path: row.get(2)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn speaker_exists(&self, speaker_id: i64) -> Result<bool> {
        let mut stmt = self
            .conn
            .prepare("SELECT COUNT(*) FROM speakers WHERE id = ?1")?;
        let count: i64 = stmt.query_row([speaker_id], |row| row.get(0))?;
        Ok(count > 0)
    }

    pub fn speaker_frame_count(&self, speaker_id: i64) -> Result<u64> {
        let mut stmt = self
            .conn
            .prepare("SELECT COUNT(*) FROM spans WHERE speaker_id = ?1")?;
        let count: i64 = stmt.query_row([speaker_id], |row| row.get(0))?;
        Ok(count as u64)
    }

    pub fn speaker_source_count(&self, speaker_id: i64) -> Result<u64> {
        let mut stmt = self
            .conn
            .prepare("SELECT COUNT(DISTINCT source_id) FROM spans WHERE speaker_id = ?1")?;
        let count: i64 = stmt.query_row([speaker_id], |row| row.get(0))?;
        Ok(count as u64)
    }
}
