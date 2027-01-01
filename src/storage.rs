//! Safe, bounded, atomic local file storage with private Unix permissions.
//!
//! Defends against symlink attacks, directory/device reads, unbounded memory
//! allocation, and partial writes during crashes.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Returns the platform-appropriate configuration directory for this user.
///
/// Rejects empty or relative environment paths rather than falling back to the
/// current working directory.
pub fn app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        let home_path = PathBuf::from(home);
        if !home_path.is_absolute() {
            return None;
        }
        Some(
            home_path
                .join("Library")
                .join("Application Support")
                .join("BrownNoiseStudio"),
        )
    }

    #[cfg(not(target_os = "macos"))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let xdg_path = PathBuf::from(xdg);
            if xdg_path.is_absolute() {
                return Some(xdg_path.join("brown-noise-generator"));
            }
        }
        let home = std::env::var_os("HOME")?;
        let home_path = PathBuf::from(home);
        if !home_path.is_absolute() {
            return None;
        }
        Some(home_path.join(".config").join("brown-noise-generator"))
    }
}

/// Reads a UTF-8 file only if it is a regular file (never a symlink) and does
/// not exceed `max_bytes`.
///
/// On Unix, compares `(dev, ino)` between `symlink_metadata` and the opened
/// file descriptor metadata to catch symlink or file swaps (TOCTOU). Uses
/// `Read::take(max_bytes + 1)` so allocation is strictly bounded even if the
/// file grows concurrently.
pub fn read_bounded_string(path: &Path, max_bytes: u64) -> Option<String> {
    let lmeta = fs::symlink_metadata(path).ok()?;
    let ltype = lmeta.file_type();
    if ltype.is_symlink() || !ltype.is_file() || lmeta.len() > max_bytes {
        return None;
    }

    let file = fs::File::open(path).ok()?;
    let fmeta = file.metadata().ok()?;
    if !fmeta.file_type().is_file() {
        return None;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if fmeta.dev() != lmeta.dev() || fmeta.ino() != lmeta.ino() {
            return None;
        }
    }

    // Read at most `max_bytes + 1` bytes so a concurrent append can never trigger
    // unbounded memory allocation.
    let limit = max_bytes.saturating_add(1);
    let mut data = Vec::new();
    file.take(limit).read_to_end(&mut data).ok()?;
    if (data.len() as u64) > max_bytes {
        return None;
    }
    String::from_utf8(data).ok()
}

/// Atomically writes `contents` to `path` via a unique sibling temporary file
/// with owner-only permissions (`0600` on Unix) and `0700` parent directory.
///
/// Refuses to write if the parent directory itself is a symlink.
pub fn write_atomic_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no parent")
    })?;

    if let Ok(meta) = fs::symlink_metadata(parent) {
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "refusing to write inside a symlinked directory",
            ));
        }
    }

    ensure_private_dir(parent)?;

    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("data");
    let pid = std::process::id();

    let (tmp_path, mut file) = create_unique_temp(parent, file_name, pid)?;

    let write_res = (|| -> std::io::Result<()> {
        file.write_all(contents)?;
        file.sync_all()?;
        Ok(())
    })();

    drop(file);

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    // Best-effort directory fsync so the rename metadata is durable on Unix.
    #[cfg(unix)]
    {
        let _ = fs::File::open(parent).and_then(|d| d.sync_all());
    }

    Ok(())
}

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o700);
        let _ = fs::set_permissions(dir, perms);
    }
    Ok(())
}

fn create_unique_temp(
    parent: &Path,
    file_name: &str,
    pid: u32,
) -> std::io::Result<(PathBuf, fs::File)> {
    for _ in 0..32 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{seq}"));

        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }

        match opts.open(&tmp_path) {
            Ok(file) => return Ok((tmp_path, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }

    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate unique temporary file",
    ))
}
