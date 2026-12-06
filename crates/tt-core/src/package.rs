//! Opening .apkg / .colpkg files (zip archives) in all known layouts:
//!
//! * legacy 1: `collection.anki2`, `media` JSON map, raw media files
//! * legacy 2: `collection.anki21`, same media layout
//! * latest:   `collection.anki21b` (zstd), `meta` + `media` protobuf (zstd),
//!   every media file zstd-compressed.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::proto::Message;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageVersion {
    Legacy1,
    Legacy2,
    Latest,
}

#[derive(Debug, Clone)]
pub struct MediaEntry {
    /// Name of the entry inside the zip ("0", "1", …).
    pub zip_name: String,
    /// Real filename referenced by notes.
    pub filename: String,
}

pub struct Package {
    zip: ZipArchive<File>,
    pub version: PackageVersion,
    pub media: Vec<MediaEntry>,
}

fn zip_has(zip: &ZipArchive<File>, name: &str) -> bool {
    zip.index_for_name(name).is_some()
}

impl Package {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let file = File::open(path)?;
        let mut zip = ZipArchive::new(file)
            .map_err(|_| Error::Format("não é um pacote .apkg/.colpkg válido".into()))?;

        let mut version = None;
        if zip_has(&zip, "meta") {
            let mut buf = Vec::new();
            zip.by_name("meta")?.read_to_end(&mut buf)?;
            if let Ok(m) = Message::parse(&buf) {
                version = match m.uint(1) {
                    1 => Some(PackageVersion::Legacy1),
                    2 => Some(PackageVersion::Legacy2),
                    3 => Some(PackageVersion::Latest),
                    _ => None,
                };
            }
        }
        let version = match version {
            Some(v) => v,
            None if zip_has(&zip, "collection.anki21b") => PackageVersion::Latest,
            None if zip_has(&zip, "collection.anki21") => PackageVersion::Legacy2,
            None if zip_has(&zip, "collection.anki2") => PackageVersion::Legacy1,
            None => return Err(Error::Format("o pacote não contém uma coleção".into())),
        };

        let media = read_media_list(&mut zip, version)?;
        Ok(Package { zip, version, media })
    }

    fn collection_name(&self) -> &'static str {
        match self.version {
            PackageVersion::Legacy1 => "collection.anki2",
            PackageVersion::Legacy2 => "collection.anki21",
            PackageVersion::Latest => "collection.anki21b",
        }
    }

    /// Writes the SQLite collection to a temporary file and returns it.
    pub fn extract_collection(&mut self) -> Result<tempfile::NamedTempFile> {
        let name = self.collection_name();
        let mut tmp = tempfile::NamedTempFile::new()?;
        {
            let mut entry = self.zip.by_name(name)?;
            if self.version == PackageVersion::Latest {
                let mut dec = zstd::stream::read::Decoder::new(&mut entry)?;
                std::io::copy(&mut dec, tmp.as_file_mut())?;
            } else {
                std::io::copy(&mut entry, tmp.as_file_mut())?;
            }
        }
        tmp.as_file_mut().flush()?;
        Ok(tmp)
    }

    /// Reads one media file's bytes (decompressing if needed).
    pub fn read_media(&mut self, entry: &MediaEntry) -> Result<Vec<u8>> {
        let mut raw = self.zip.by_name(&entry.zip_name)?;
        let mut out = Vec::with_capacity(raw.size() as usize);
        if self.version == PackageVersion::Latest {
            zstd::stream::read::Decoder::new(&mut raw)?.read_to_end(&mut out)?;
        } else {
            raw.read_to_end(&mut out)?;
        }
        Ok(out)
    }
}

fn read_media_list(zip: &mut ZipArchive<File>, version: PackageVersion) -> Result<Vec<MediaEntry>> {
    if !zip_has(zip, "media") {
        return Ok(vec![]);
    }
    let mut raw = Vec::new();
    zip.by_name("media")?.read_to_end(&mut raw)?;

    if version == PackageVersion::Latest {
        let buf = zstd::decode_all(&raw[..])?;
        let msg = Message::parse(&buf)?;
        let mut out = Vec::new();
        for (idx, e) in msg.messages(1)?.into_iter().enumerate() {
            let legacy = e.uint(255);
            let zip_name = if legacy != 0 { legacy.to_string() } else { idx.to_string() };
            out.push(MediaEntry { zip_name, filename: e.string(1) });
        }
        Ok(out)
    } else {
        if raw.is_empty() {
            return Ok(vec![]);
        }
        let map: std::collections::HashMap<String, String> = serde_json::from_slice(&raw)?;
        let mut out: Vec<MediaEntry> = map
            .into_iter()
            .map(|(zip_name, filename)| MediaEntry { zip_name, filename })
            .collect();
        out.sort_by_key(|e| e.zip_name.parse::<u64>().unwrap_or(u64::MAX));
        Ok(out)
    }
}
