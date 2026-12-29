//! The archive read off the disk: roots, folders and their rolls, projects, the ONI Trash, favourites,
//! and the SQLite index, a disposable cache rebuilt from the sidecars, which stay the only truth.

pub mod absence;
pub mod archive_tree;
pub mod capture;
pub mod collection;
pub use oni_settings::exif;
pub mod file_names;
pub mod film_group;
pub mod folders;
pub mod history;
pub mod info;
pub mod index;
pub mod journal;
pub mod kept;
pub mod library;
pub mod migrate;
pub mod names;
pub mod navigator;
pub mod paths;
pub mod places;
pub mod presence;
pub mod project;
pub mod project_standing;
pub mod project_tree;
pub mod refusal;
pub mod relink;
pub mod rgb_passes;
pub mod roll_folder;
pub mod roll_membership;
pub mod roots;
pub mod state;
pub mod trash;
pub mod watching;
pub mod wrapped;

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub use film_group::FilmGroup;
pub use index::{Entry, LibraryIndex};
pub use oni_settings::{Date, Film, Id, Medal};

/// `Date.distantPast`, the date an undated value sorts before every real one with.
pub const DISTANT_PAST_SECONDS: f64 = -63_114_076_800.0;

pub fn distant_past() -> Date {
    Date::since_reference_date(DISTANT_PAST_SECONDS)
}

/// Seconds since 2001, the scale every order and comparison in the archive reads.
pub(crate) fn seconds(date: Date) -> f64 {
    date.time_interval_since_reference_date()
}

/// `date.addingTimeInterval(seconds)`.
pub fn later(date: Date, by: f64) -> Date {
    Date::since_reference_date(date.time_interval_since_reference_date() + by)
}

/// `write_atomically` over a small file this app can read, or over none: a file the disk refuses
/// (access denied, a disk error) is kept as it is and the write refused, never a blank in its place.
pub fn replace_readable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match refused_before(path).map_or_else(|| std::fs::read(path), Err) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Err(refusal::own(e.kind(), oni_i18n::tr!("{file} cannot be read, so it is kept as it is: {error}", file = file, error = refusal::unread(&e))))
        }
        _ => oni_settings::atomic::write_atomically(path, bytes),
    }
}

/// The files the disk refused to read since the launch, by the refusal's kind and number: what stands for one here is
/// not what it holds, so it is written over by none until the next launch reads it.
static UNREAD: Mutex<BTreeMap<PathBuf, (ErrorKind, Option<i32>)>> = Mutex::new(BTreeMap::new());

fn refused_before(path: &Path) -> Option<std::io::Error> {
    let (kind, code) = *UNREAD.lock().unwrap_or_else(PoisonError::into_inner).get(path)?;
    Some(code.map_or_else(|| kind.into(), std::io::Error::from_raw_os_error))
}

/// A file `replace_readable` writes, a refusal of the disk kept for it.
pub(crate) fn read_kept(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path).inspect_err(|e| {
        if e.kind() != ErrorKind::NotFound {
            UNREAD.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_path_buf(), (e.kind(), e.raw_os_error()));
        }
    })
}

/// A JSON file of the support folder, `None` when absent or unreadable; one that does not parse is
/// set aside before anything writes it, so whatever it held stays readable by a hand.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let data = read_kept(path).ok()?;
    let parsed = serde_json::from_slice(&data);
    if parsed.is_err() {
        let _ = set_aside(path);
    }
    parsed.ok()
}

/// A support file that does not parse renamed beside itself, `<name>.unreadable-<stamp>`, so whatever it
/// held stays readable by a hand.
pub fn set_aside(path: &Path) -> std::io::Result<()> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::rename(path, path.with_file_name(format!("{name}.unreadable-{stamp}")))
}

/// `Date` as a plain `JSONEncoder` writes a required one: seconds since 2001-01-01, as old files keep it.
pub(crate) mod reference_date {
    use oni_settings::Date;
    use serde::{Deserialize, Deserializer};

    #[cfg(test)]
    pub fn serialize<S: serde::Serializer>(date: &Date, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(date.time_interval_since_reference_date())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        Ok(Date::since_reference_date(f64::deserialize(d)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_the_disk_refused_to_read_is_not_written_over_since() {
        let scratch = scratch::Scratch::new("unread");
        let kept = |name: &str, refused: bool| {
            let kept_at = scratch.path().join(name);
            if refused {
                // A folder standing there refuses the read as a disk does, then the file reads again.
                std::fs::create_dir(&kept_at).unwrap();
                assert_eq!(read_json::<Vec<u8>>(&kept_at), None);
                std::fs::remove_dir(&kept_at).unwrap();
            }
            std::fs::write(&kept_at, b"[1,2,3]").unwrap();
            let written = replace_readable(&kept_at, b"[]").is_ok();
            (written, std::fs::read(&kept_at).unwrap())
        };
        assert_eq!(kept("refused.json", true), (false, b"[1,2,3]".to_vec()));
        // Twin: one that always read is written over.
        assert_eq!(kept("read.json", false), (true, b"[]".to_vec()));
    }
}

#[cfg(test)]
pub(crate) mod scratch {
    use std::path::{Path, PathBuf};

    /// An empty folder of this test's own under the system's temporary directory, removed on drop.
    pub struct Scratch(pub PathBuf);

    impl Scratch {
        pub fn new(label: &str) -> Scratch {
            let stamp =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            let folder = std::env::temp_dir().join(format!("oni-library-{label}-{}-{stamp}", std::process::id()));
            std::fs::create_dir_all(&folder).expect("scratch folder");
            Scratch(PathBuf::from(crate::paths::canonical(&folder)))
        }

        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
