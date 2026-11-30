use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

const HASH_CHARS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub sha256: String,
    pub size: u64,
}

/** Every file of a snapshot, keyed by its `/`-separated relative path; empty folders are not recorded. */
#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    files: BTreeMap<String, FileEntry>,
}

impl Manifest {
    pub fn files(&self) -> &BTreeMap<String, FileEntry> {
        &self.files
    }

    pub fn total_size(&self) -> u64 {
        self.files.values().map(|entry| entry.size).sum()
    }

    pub fn of_folder(root: &Path) -> io::Result<Self> {
        let mut files = BTreeMap::new();
        add_folder(root, "", &mut files)?;
        Ok(Self { files })
    }

    pub fn to_text(&self) -> String {
        self.files
            .iter()
            .map(|(path, entry)| format!("{}\t{}\t{path}\n", entry.sha256, entry.size))
            .collect()
    }

    /** Treats the text as hostile: a path that could leave the restore folder is rejected. */
    pub fn parse(text: &str) -> io::Result<Self> {
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid manifest");
        let mut files = BTreeMap::new();
        let mut total: u64 = 0;
        for line in text.lines() {
            let [sha256, size, path] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(invalid());
            };
            let size: u64 = size.parse().map_err(|_| invalid())?;
            total = total.checked_add(size).ok_or_else(invalid)?;
            let is_hash = sha256.len() == HASH_CHARS
                && sha256
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
            let entry = FileEntry {
                sha256: sha256.to_string(),
                size,
            };
            if !is_hash || !is_safe_path(path) || files.insert(path.to_string(), entry).is_some() {
                return Err(invalid());
            }
        }
        Ok(Self { files })
    }
}

/** Returns the lowercase SHA-256 and the size of the bytes that were hashed. */
pub fn hash_file(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0; 64 * 1024];
    let mut hasher = Sha256::new();
    let mut size = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((to_hex(&hasher.finalize()), size))
}

pub fn hash_text(text: &str) -> String {
    to_hex(&Sha256::digest(text.as_bytes()))
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn is_safe_path(path: &str) -> bool {
    let has_forbidden_character = path.chars().any(|c| c.is_control() || c == '\\');
    !has_forbidden_character
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn add_folder(
    folder: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, FileEntry>,
) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("file name is not UTF-8"))?;
        let path = format!("{prefix}{name}");
        if !is_safe_path(&path) {
            return Err(io::Error::other("file name cannot be put in a manifest"));
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            add_folder(&entry.path(), &format!("{path}/"), files)?;
        } else if kind.is_file() {
            let (sha256, size) = hash_file(&entry.path())?;
            files.insert(path, FileEntry { sha256, size });
        } else {
            return Err(io::Error::other("snapshot contains a link or special file"));
        }
    }
    Ok(())
}
