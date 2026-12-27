//! Writing received files: a hidden part file in the destination, renamed to a free name once verified.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use tokio::io::{AsyncWriteExt, BufWriter};

const WRITE_BUFFER: usize = 1 << 20;
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Keeps only the last path component and characters every target file system accepts.
pub fn sanitize_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or("");
    let cleaned: String =
        last.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']);
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.') {
        return "file".into();
    }
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = RESERVED.contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if device { format!("_{cleaned}") } else { cleaned.into() }
}

/// A name the inbox never writes: a dot name hides, and a `.json` would land as an original's
/// sidecar or as the roll marker (`.oni-roll.json`), read as the truth on the next open.
pub fn refused_name(name: &str) -> bool {
    let name = sanitize_file_name(name);
    name.starts_with('.') || name.to_ascii_lowercase().ends_with(".json")
}

const PART: (&str, &str) = (".oni-", ".part");

/// Every part file in `dir` no transfer holds, in this process or another, removed: one cut short by the app's end
/// leaves its own, and its lock goes with it.
pub(crate) fn reclaimed(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name.to_str().is_some_and(|n| n.starts_with(PART.0) && n.ends_with(PART.1));
        let part = entry.path();
        if ours && std::fs::File::open(&part).is_ok_and(|file| file.try_lock().is_ok()) {
            let _ = std::fs::remove_file(&part);
        }
    }
}

/// A file being received, locked until it is named. Dropped before `finish`, it deletes itself, so a failed upload leaves nothing.
pub(crate) struct PartFile {
    path: PathBuf,
    writer: Option<BufWriter<tokio::fs::File>>,
    hasher: Sha256,
    pub(crate) written: u64,
}

impl PartFile {
    pub(crate) async fn create(dir: &Path) -> io::Result<Self> {
        let path = dir.join(format!("{}{}{}", PART.0, crate::random_id(), PART.1));
        let file = tokio::fs::OpenOptions::new().write(true).create_new(true).open(&path).await?.into_std().await;
        // A disk that holds no lock receives all the same: a sweep there takes no lock either, and leaves every part.
        let _ = file.try_lock();
        let file = tokio::fs::File::from_std(file);
        Ok(Self { path, writer: Some(BufWriter::with_capacity(WRITE_BUFFER, file)), hasher: Sha256::new(), written: 0 })
    }

    pub(crate) async fn write(&mut self, chunk: &[u8]) -> io::Result<()> {
        self.hasher.update(chunk);
        self.written += chunk.len() as u64;
        self.writer.as_mut().expect("open until finish").write_all(chunk).await
    }

    /// Flushes to disk and returns the lowercase hex SHA-256 of everything written.
    pub(crate) async fn seal(&mut self) -> io::Result<String> {
        let writer = self.writer.as_mut().expect("open until finish");
        writer.flush().await?;
        writer.get_ref().sync_all().await?;
        Ok(crate::identity::hex(&self.hasher.clone().finalize()))
    }

    /// Moves the sealed file to `dir/name`, or `name (n)` when taken; `lock` serialises the free-name check.
    pub(crate) async fn finish(mut self, dir: &Path, name: &str, lock: Arc<Mutex<()>>) -> io::Result<PathBuf> {
        let held = match self.writer.take() {
            Some(writer) => Some(writer.into_inner().into_std().await),
            None => None,
        };
        let part = std::mem::take(&mut self.path);
        let (dir, name) = (dir.to_path_buf(), name.to_string());
        tokio::task::spawn_blocking(move || {
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            let target = free_path(&dir, &name);
            let named = std::fs::rename(&part, &target).map(|_| target).inspect_err(|_| {
                let _ = std::fs::remove_file(&part);
            });
            drop(held);
            named
        })
        .await
        .map_err(io::Error::other)?
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        drop(self.writer.take());
        if !self.path.as_os_str().is_empty() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|c| !c.exists()).expect("unbounded")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_every_directory_part() {
        for (input, want) in [
            ("../../evil.txt", "evil.txt"),
            ("/etc/passwd", "passwd"),
            ("..\\..\\win.ini", "win.ini"),
            ("C:\\Windows\\x.dll", "x.dll"),
            ("..", "file"),
            ("dir/", "dir"),
            ("", "file"),
            ("a:b?.dng", "a_b_.dng"),
            ("con.txt", "_con.txt"),
            ("COM1", "_COM1"),
            ("COMET.txt", "COMET.txt"),
            ("trailing. ", "trailing"),
            ("P1072392.RW2", "P1072392.RW2"),
        ] {
            assert_eq!(sanitize_file_name(input), want, "{input}");
        }
    }

    #[test]
    fn a_sidecar_a_roll_marker_or_a_dot_name_is_refused() {
        for name in ["DSC_0001.NEF.json", ".oni-roll.json", "x.JSON", ".hidden", "../.profile", "a/b.json"] {
            assert!(refused_name(name), "{name}");
        }
        // Twin: originals and their look-alikes are received.
        for name in ["DSC_0001.NEF", "P1072392.RW2", "scan.dng", "notes.json.txt", "json"] {
            assert!(!refused_name(name), "{name}");
        }
    }

    #[test]
    fn free_path_suffixes_before_the_extension() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(free_path(dir.path(), "a.dng"), dir.path().join("a.dng"));
        std::fs::write(dir.path().join("a.dng"), b"").unwrap();
        std::fs::write(dir.path().join("a (1).dng"), b"").unwrap();
        assert_eq!(free_path(dir.path(), "a.dng"), dir.path().join("a (2).dng"));
        std::fs::write(dir.path().join(".rc"), b"").unwrap();
        assert_eq!(free_path(dir.path(), ".rc"), dir.path().join(".rc (1)"));
    }

    #[tokio::test]
    async fn a_part_received_is_held_from_a_sweep_until_it_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let mut part = PartFile::create(dir.path()).await.unwrap();
        part.write(b"photo").await.unwrap();
        reclaimed(dir.path());
        assert!(part.path.exists());
        part.seal().await.unwrap();
        let named = part.finish(dir.path(), "a.dng", Arc::default()).await.unwrap();
        assert_eq!(std::fs::read(&named).unwrap(), b"photo");
        // Twin: the same part with no transfer holding it goes.
        let dead = dir.path().join(".oni-dead.part");
        std::fs::write(&dead, b"").unwrap();
        reclaimed(dir.path());
        assert!(!dead.exists() && named.exists());
    }
}
