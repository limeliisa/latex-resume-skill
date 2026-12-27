//! Pure-Rust full-library verified ZIP backup and non-destructive restore.
//!
//! Exports the entire local Resume Library (`library.json`, `resumes/`, `docs/`)
//! into a portable ZIP archive with a per-file SHA-256 `backup-manifest.json`, and
//! restores backups non-destructively after strict Zip-Slip, zip-bomb, and SHA-256
//! integrity checks.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::library::{
    LibraryDoc, ResumeMeta, ensure_library, list_docs, list_resumes, now_iso8601_utc,
    validate_slug,
};
use crate::logos::sha256_hex;

const MANIFEST_NAME: &str = "backup-manifest.json";
const MAX_BACKUP_FILES: usize = 5_000;
const MAX_BACKUP_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConflictStrategy {
    Skip,
    Rename,
}

impl ConflictStrategy {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "skip" => Ok(Self::Skip),
            "rename" => Ok(Self::Rename),
            other => Err(format!(
                "Unsupported restore conflict strategy '{other}'; choose 'skip' or 'rename'"
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileEntry {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub schema_version: u32,
    pub created_at: String,
    pub app_version: String,
    pub resume_ids: Vec<String>,
    pub doc_ids: Vec<String>,
    pub files: Vec<BackupFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupExportReport {
    pub output_path: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub resume_count: usize,
    pub doc_count: usize,
    pub archive_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRestoreReport {
    pub restored_resumes: Vec<String>,
    pub renamed_resumes: Vec<(String, String)>,
    pub skipped_resumes: Vec<String>,
    pub restored_docs: usize,
    pub skipped_docs: usize,
    pub verified_files: usize,
}

fn validate_archive_rel_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.contains('\\') || raw.starts_with('/') {
        return Err(format!("Unsafe archive entry path: {raw}"));
    }
    let rel = Path::new(raw);
    let mut parts: Vec<String> = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(s) => {
                let text = s.to_str().ok_or_else(|| format!("Non-UTF8 path: {raw}"))?;
                if text.is_empty() || text == "." || text == ".." {
                    return Err(format!("Unsafe archive component: {raw}"));
                }
                parts.push(text.to_string());
            }
            _ => return Err(format!("Path traversal rejected in backup archive: {raw}")),
        }
    }
    if parts.is_empty() {
        return Err("Empty archive path".to_string());
    }
    match parts[0].as_str() {
        "library.json" if parts.len() == 1 => {}
        "resumes" if parts.len() >= 3 => {
            validate_slug(&parts[1])?;
        }
        "docs" if parts.len() >= 2 => {}
        _ => {
            return Err(format!(
                "Disallowed top-level path in backup archive: {raw}"
            ));
        }
    }
    Ok(rel.to_path_buf())
}

fn collect_files_recursive(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("Failed reading {}: {e}", dir.display()))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("Failed inspecting {}: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_files_recursive(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| format!("Failed relativizing path: {e}"))?;
            let rel_posix = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel_posix, path));
        }
    }
    Ok(())
}

/// Export the entire local Resume Library (`library.json`, `resumes/`, `docs/`)
/// into a portable ZIP archive with a verified SHA-256 manifest.
pub fn export_library_backup(
    library_root: &Path,
    dest_zip: &Path,
) -> Result<BackupExportReport, String> {
    if !library_root.is_dir() {
        return Err(format!(
            "Library root does not exist: {}",
            library_root.display()
        ));
    }
    if let Some(parent) = dest_zip.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating backup directory: {e}"))?;
    }

    let resumes = list_resumes(library_root)?;
    let docs = list_docs(library_root)?;

    let mut files_to_pack: Vec<(String, PathBuf)> = Vec::new();
    let cfg_path = library_root.join("library.json");
    if cfg_path.is_file() {
        files_to_pack.push(("library.json".to_string(), cfg_path));
    }
    collect_files_recursive(library_root, &library_root.join("resumes"), &mut files_to_pack)?;
    collect_files_recursive(library_root, &library_root.join("docs"), &mut files_to_pack)?;

    if files_to_pack.len() > MAX_BACKUP_FILES {
        return Err(format!(
            "Library contains {} files, exceeding safety limit ({MAX_BACKUP_FILES})",
            files_to_pack.len()
        ));
    }

    let tmp_path = dest_zip.with_extension("zip.tmp");
    let file = File::create(&tmp_path)
        .map_err(|e| format!("Failed creating temporary backup file: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    let mut manifest_entries = Vec::with_capacity(files_to_pack.len());
    let mut total_bytes: u64 = 0;

    for (rel_path, abs_path) in &files_to_pack {
        validate_archive_rel_path(rel_path)?;
        let data = fs::read(abs_path)
            .map_err(|e| format!("Failed reading {}: {e}", abs_path.display()))?;
        let len = data.len() as u64;
        total_bytes = total_bytes
            .checked_add(len)
            .ok_or_else(|| "Backup size overflow".to_string())?;
        if total_bytes > MAX_BACKUP_UNCOMPRESSED_BYTES {
            let _ = fs::remove_file(&tmp_path);
            return Err("Library exceeds 256 MiB backup limit".to_string());
        }
        let hash = sha256_hex(&data);
        zip.start_file(rel_path, opts)
            .map_err(|e| format!("ZIP write error on {rel_path}: {e}"))?;
        zip.write_all(&data)
            .map_err(|e| format!("ZIP write error on {rel_path}: {e}"))?;
        manifest_entries.push(BackupFileEntry {
            path: rel_path.clone(),
            bytes: len,
            sha256: hash,
        });
    }

    let manifest = BackupManifest {
        schema_version: 1,
        created_at: now_iso8601_utc(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        resume_ids: resumes.iter().map(|r| r.id.clone()).collect(),
        doc_ids: docs.iter().map(|d| d.id.clone()).collect(),
        files: manifest_entries,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| format!("Failed serializing backup manifest: {e}"))?;
    zip.start_file(MANIFEST_NAME, opts)
        .map_err(|e| format!("ZIP write error on manifest: {e}"))?;
    zip.write_all(&manifest_bytes)
        .map_err(|e| format!("ZIP write error on manifest: {e}"))?;
    zip.finish()
        .map_err(|e| format!("Failed finalizing backup archive: {e}"))?;

    if dest_zip.exists() {
        let _ = fs::remove_file(dest_zip);
    }
    fs::rename(&tmp_path, dest_zip)
        .map_err(|e| format!("Failed committing backup archive: {e}"))?;

    let archive_bytes = fs::read(dest_zip)
        .map_err(|e| format!("Failed hashing backup archive: {e}"))?;
    let archive_sha256 = sha256_hex(&archive_bytes);

    Ok(BackupExportReport {
        output_path: dest_zip.to_string_lossy().to_string(),
        total_files: manifest.files.len(),
        total_bytes,
        resume_count: manifest.resume_ids.len(),
        doc_count: manifest.doc_ids.len(),
        archive_sha256,
    })
}

/// Strictly verify a backup archive's structure, path safety, size bounds, and
/// per-file SHA-256 checksums without modifying any files on disk.
pub fn verify_library_backup(zip_path: &Path) -> Result<BackupManifest, String> {
    let file = File::open(zip_path)
        .map_err(|e| format!("Failed opening backup {}: {e}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Invalid ZIP backup {}: {e}", zip_path.display()))?;

    if archive.len() > MAX_BACKUP_FILES + 1 {
        return Err("Backup archive exceeds maximum allowed file count".to_string());
    }

    // Reject any unsafe paths across ALL entries in the archive first
    let mut archive_names = BTreeSet::new();
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed reading ZIP entry #{i}: {e}"))?;
        let name = entry.name().to_string();
        if name != MANIFEST_NAME {
            validate_archive_rel_path(&name)?;
        }
        archive_names.insert(name);
    }

    let manifest: BackupManifest = {
        let mut mfile = archive
            .by_name(MANIFEST_NAME)
            .map_err(|_| "Backup archive is missing backup-manifest.json".to_string())?;
        let mut buf = Vec::new();
        mfile
            .read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading backup manifest: {e}"))?;
        serde_json::from_slice(&buf)
            .map_err(|e| format!("Invalid backup-manifest.json: {e}"))?
    };

    if manifest.schema_version != 1 {
        return Err(format!(
            "Unsupported backup schema_version: {}",
            manifest.schema_version
        ));
    }

    let mut manifest_names = BTreeSet::new();
    let mut total_bytes: u64 = 0;
    for entry in &manifest.files {
        validate_archive_rel_path(&entry.path)?;
        if !manifest_names.insert(entry.path.clone()) {
            return Err(format!("Duplicate manifest entry: {}", entry.path));
        }
        let mut zf = archive
            .by_name(&entry.path)
            .map_err(|_| format!("Backup missing manifest file: {}", entry.path))?;
        let mut data = Vec::new();
        zf.read_to_end(&mut data)
            .map_err(|e| format!("Failed reading {}: {e}", entry.path))?;
        let actual_len = data.len() as u64;
        total_bytes = total_bytes
            .checked_add(actual_len)
            .ok_or_else(|| "Backup size overflow".to_string())?;
        if total_bytes > MAX_BACKUP_UNCOMPRESSED_BYTES {
            return Err("Backup exceeds maximum allowed uncompressed size (256 MiB)".to_string());
        }
        if actual_len != entry.bytes {
            return Err(format!(
                "Size mismatch for {}: expected {} bytes, got {}",
                entry.path, entry.bytes, actual_len
            ));
        }
        let actual_hash = sha256_hex(&data);
        if actual_hash != entry.sha256 {
            return Err(format!(
                "SHA-256 integrity check failed for {}",
                entry.path
            ));
        }
    }

    for name in &archive_names {
        if name != MANIFEST_NAME && !manifest_names.contains(name) {
            return Err(format!("Unmanifested file found in backup archive: {name}"));
        }
    }

    Ok(manifest)
}

fn allocate_renamed_slug(resumes_dir: &Path, base_id: &str) -> String {
    for n in 1..10_000 {
        let candidate = format!("{base_id}-restored-{n}");
        if !resumes_dir.join(&candidate).exists() {
            return candidate;
        }
    }
    format!("{base_id}-restored-extra")
}

/// Non-destructively restore a SHA-256 verified backup archive into `library_root`.
pub fn restore_library_backup(
    library_root: &Path,
    skill_dir: &Path,
    zip_path: &Path,
    strategy: ConflictStrategy,
) -> Result<BackupRestoreReport, String> {
    let manifest = verify_library_backup(zip_path)?;
    ensure_library(library_root, skill_dir)?;

    let file = File::open(zip_path)
        .map_err(|e| format!("Failed opening backup {}: {e}", zip_path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| format!("Invalid ZIP backup {}: {e}", zip_path.display()))?;

    let resumes_dir = library_root.join("resumes");
    let docs_dir = library_root.join("docs");
    fs::create_dir_all(&resumes_dir)
        .map_err(|e| format!("Failed creating resumes dir: {e}"))?;
    fs::create_dir_all(&docs_dir)
        .map_err(|e| format!("Failed creating docs dir: {e}"))?;

    // Discover resume IDs present in archive
    let mut archive_resume_ids = BTreeSet::new();
    for entry in &manifest.files {
        let mut parts = entry.path.split('/');
        if parts.next() == Some("resumes")
            && let Some(id) = parts.next()
        {
            archive_resume_ids.insert(id.to_string());
        }
    }

    let mut resume_target_map: HashMap<String, Option<String>> = HashMap::new();
    let mut restored_resumes = Vec::new();
    let mut renamed_resumes = Vec::new();
    let mut skipped_resumes = Vec::new();

    for orig_id in archive_resume_ids {
        let target_exists = resumes_dir.join(&orig_id).exists();
        if !target_exists {
            resume_target_map.insert(orig_id.clone(), Some(orig_id.clone()));
            restored_resumes.push(orig_id);
        } else {
            match strategy {
                ConflictStrategy::Skip => {
                    resume_target_map.insert(orig_id.clone(), None);
                    skipped_resumes.push(orig_id);
                }
                ConflictStrategy::Rename => {
                    let new_id = allocate_renamed_slug(&resumes_dir, &orig_id);
                    resume_target_map.insert(orig_id.clone(), Some(new_id.clone()));
                    renamed_resumes.push((orig_id, new_id));
                }
            }
        }
    }

    // Write resume files
    for entry in &manifest.files {
        if !entry.path.starts_with("resumes/") {
            continue;
        }
        let mut parts = entry.path.splitn(3, '/');
        let _ = parts.next();
        let orig_id = match parts.next() {
            Some(id) => id,
            None => continue,
        };
        let rest = match parts.next() {
            Some(r) => r,
            None => continue,
        };
        let Some(Some(target_id)) = resume_target_map.get(orig_id) else {
            continue;
        };

        let mut zf = archive
            .by_name(&entry.path)
            .map_err(|e| format!("Failed reading {}: {e}", entry.path))?;
        let mut data = Vec::new();
        zf.read_to_end(&mut data)
            .map_err(|e| format!("Failed extracting {}: {e}", entry.path))?;

        // If renamed, rewrite meta.json's `id` field so metadata stays self-consistent
        if rest == "meta.json"
            && target_id != orig_id
            && let Ok(mut meta) = serde_json::from_slice::<ResumeMeta>(&data)
        {
            meta.id = target_id.clone();
            if let Ok(rewritten) = serde_json::to_vec_pretty(&meta) {
                data = rewritten;
            }
        }

        let dst = resumes_dir.join(target_id).join(rest);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating dir {}: {e}", parent.display()))?;
        }
        fs::write(&dst, &data)
            .map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
    }

    // Merge docs non-destructively (preserve existing docs, add missing docs & files)
    let mut existing_docs = list_docs(library_root)?;
    let existing_doc_ids: BTreeSet<String> = existing_docs.iter().map(|d| d.id.clone()).collect();
    let mut restored_docs = 0usize;
    let mut skipped_docs = 0usize;

    let backup_docs: Vec<LibraryDoc> = if let Ok(mut idx_file) = archive.by_name("docs/index.json") {
        let mut buf = Vec::new();
        idx_file
            .read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading backup docs/index.json: {e}"))?;
        serde_json::from_slice(&buf).unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut allowed_doc_files: BTreeSet<String> = BTreeSet::new();
    for mut doc in backup_docs {
        if existing_doc_ids.contains(&doc.id) {
            skipped_docs += 1;
        } else {
            // Remap linked_resume_ids if any linked resume was renamed during restore
            doc.linked_resume_ids = doc
                .linked_resume_ids
                .into_iter()
                .map(|orig| match resume_target_map.get(&orig) {
                    Some(Some(new_id)) => new_id.clone(),
                    _ => orig,
                })
                .collect();
            allowed_doc_files.insert(format!("docs/files/{}", doc.filename));
            existing_docs.push(doc);
            restored_docs += 1;
        }
    }

    for entry in &manifest.files {
        if !entry.path.starts_with("docs/") || entry.path == "docs/index.json" {
            continue;
        }
        // Only write doc files that don't already exist on disk (or belong to newly restored docs)
        let dst = library_root.join(&entry.path);
        if dst.exists() && !allowed_doc_files.contains(&entry.path) {
            continue;
        }
        if !dst.exists() {
            let mut zf = archive
                .by_name(&entry.path)
                .map_err(|e| format!("Failed reading {}: {e}", entry.path))?;
            let mut data = Vec::new();
            zf.read_to_end(&mut data)
                .map_err(|e| format!("Failed extracting {}: {e}", entry.path))?;
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
            }
            fs::write(&dst, &data)
                .map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
        }
    }

    if restored_docs > 0 {
        existing_docs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        let idx_bytes = serde_json::to_vec_pretty(&existing_docs)
            .map_err(|e| format!("Failed serializing merged docs index: {e}"))?;
        fs::write(docs_dir.join("index.json"), idx_bytes)
            .map_err(|e| format!("Failed writing docs/index.json: {e}"))?;
    }

    Ok(BackupRestoreReport {
        restored_resumes,
        renamed_resumes,
        skipped_resumes,
        restored_docs,
        skipped_docs,
        verified_files: manifest.files.len(),
    })
}
