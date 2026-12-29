//! What a sidecar write that did not happen says, in the reader's language: the cause typed by the
//! sidecar, the photos named, so a refusal never reads as a success or a bare system error.

use crate::names::Platform;
use oni_i18n::{tr, trn};
use oni_settings::migrate::Refusal;
use oni_settings::sidecar::Error;
use std::fmt;
use std::io::{self, ErrorKind};
use std::sync::OnceLock;

/// One refused write, its cause in words, short enough to show whole in the editor's status line.
pub fn said(error: &Error) -> String {
    match error {
        Error::Unreachable => tr("The original cannot be found, its disk disconnected or the file moved. Nothing was changed.").into(),
        Error::Newer => tr("A newer version of ONI wrote these settings, and this one never rewrites them.").into(),
        Error::TooLong => tr("The photo's name is too long for a settings file beside it. Shorten the name to keep its edits.").into(),
        Error::Held(why) => {
            logged(error);
            held_back(why)
        }
        Error::Io(e) => own_words(e).unwrap_or_else(|| tr!("Not saved: {cause}.", cause = cause(e))),
        Error::Codec(e) => {
            logged(e);
            tr("The photo's settings file cannot be read: it is left as it is.").into()
        }
    }
}

/// `said` of a photo's settings that could not be read.
pub fn said_unread(error: &Error) -> String {
    match error {
        Error::Io(e) => own_words(e).unwrap_or_else(|| tr!("Settings not read: {cause}.", cause = unread(e))),
        other => said(other),
    }
}

/// Why a photo's settings could not be read, as a part of a sentence that names the photo.
pub fn unread_part(error: &Error) -> String {
    match error {
        Error::Io(e) => unread(e),
        Error::Unreachable => tr("it is no longer there").into(),
        Error::Newer => tr("a newer version of ONI wrote its settings").into(),
        Error::TooLong => tr("its name is too long for a settings file").into(),
        Error::Held(why) => {
            logged(error);
            held_part(why).into()
        }
        Error::Codec(e) => {
            logged(e);
            tr("its settings file cannot be read").into()
        }
    }
}

/// Why a photo's settings of an earlier format stay as they are, so it opens read-only.
pub fn held_back(why: &Refusal) -> String {
    match why {
        Refusal::Unwritable(_) => tr("This photo's settings are in an earlier format and its disk refuses to be written."),
        Refusal::ScanUnknown => tr("This photo's settings are in an earlier format and its original could not be read to place its dust strokes."),
        Refusal::CameraUnknown => tr("This photo's settings are in an earlier format and its original could not be read to keep its colours."),
        Refusal::Away => tr("This photo's settings are in an earlier format and its original is not downloaded."),
        Refusal::MatrixUnknown => tr("This photo's settings are in an earlier format and this computer does not know the colour matrix its camera was edited under."),
        Refusal::Foreign => tr("This photo's settings file was written for another photo of the same name."),
        Refusal::Drafts(_) => tr("This photo's settings are in an earlier format and its folder's Prepare the Roll file could not be read or written."),
        Refusal::Newer(_) => tr("A newer version of ONI wrote these settings, and this one never rewrites them."),
        Refusal::Unreadable(_) | Refusal::Unverified | Refusal::Moved => tr("This photo's settings are in an earlier format and could not be brought up to date."),
    }
    .into()
}

/// `held_back` as a part of a sentence that names the photo.
fn held_part(why: &Refusal) -> &'static str {
    match why {
        Refusal::Unwritable(_) => tr("its settings are in an earlier format and its disk refuses to be written"),
        Refusal::ScanUnknown | Refusal::CameraUnknown => tr("its settings are in an earlier format and its original could not be read"),
        Refusal::Away => tr("its settings are in an earlier format and its original is not downloaded"),
        Refusal::MatrixUnknown => tr("its settings are in an earlier format and this computer does not know the colour matrix it was edited under"),
        Refusal::Foreign => tr("its settings file was written for another photo of the same name"),
        Refusal::Drafts(_) => tr("its settings are in an earlier format and its folder's Prepare the Roll file could not be read or written"),
        Refusal::Newer(_) => tr("a newer version of ONI wrote its settings"),
        Refusal::Unreadable(_) | Refusal::Unverified | Refusal::Moved => tr("its settings are in an earlier format and could not be brought up to date"),
    }
}

/// A refusal ONI words itself, carried by an error of the disk's.
#[derive(Debug)]
struct Own(String);

impl fmt::Display for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Own {}

/// An error of `kind` saying `words`, ONI's own in the reader's language, which `cause` gives back as they are.
pub fn own(kind: ErrorKind, words: impl Into<String>) -> io::Error {
    io::Error::new(kind, Own(words.into()))
}

fn own_words(error: &io::Error) -> Option<String> {
    error.get_ref()?.downcast_ref::<Own>().map(ToString::to_string)
}

static LOG: OnceLock<fn(&str)> = OnceLock::new();

/// Where the words of the system and of the libraries go, which no reader is shown: the app's log, which masks them.
pub fn log_to(line: fn(&str)) {
    let _ = LOG.set(line);
}

/// `error`'s own words to the log, the reader told in ONI's.
pub fn logged(error: &dyn fmt::Display) {
    if let Some(line) = LOG.get() {
        line(&format!("refused: {error}"));
    }
}

/// What a refusal of the disk means, in words a reader knows: ONI's own where the error carries them, else its kind or
/// its number, the system's words in the log.
pub fn cause(error: &io::Error) -> String {
    if own_words(error).is_none() {
        logged(error);
    }
    cause_alone(error)
}

/// `cause`'s words alone, for a caller whose refusal is already in the log.
pub fn cause_alone(error: &io::Error) -> String {
    if let Some(words) = own_words(error) {
        return words;
    }
    if held(error, Platform::THIS) {
        return tr("another app is using it").into();
    }
    match error.kind() {
        ErrorKind::NotFound => tr("it is no longer there").into(),
        ErrorKind::PermissionDenied => tr("it cannot be written to").into(),
        ErrorKind::AlreadyExists => tr("an item of that name is already there").into(),
        ErrorKind::ReadOnlyFilesystem => tr("its disk is read-only").into(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => tr("the disk is full").into(),
        ErrorKind::InvalidFilename => tr("the disk refuses that name").into(),
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof => tr("its file is damaged").into(),
        _ => match error.raw_os_error() {
            Some(code) => tr!("the system gave error {code}", code = code),
            None => tr("an unexpected error happened").into(),
        },
    }
}

/// `cause` of a file that could not be read.
pub fn unread(error: &io::Error) -> String {
    if own_words(error).is_some() || error.kind() != ErrorKind::PermissionDenied {
        return cause(error);
    }
    logged(error);
    tr("ONI is not allowed to read it").into()
}

/// Why the library's index took no change.
pub fn index_cause(error: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    logged(error);
    match error.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => tr("the disk is full"),
        Some(ErrorCode::ReadOnly) => tr("its disk is read-only"),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => tr("another app is using it"),
        _ => tr("it cannot be written to"),
    }
    .into()
}

/// Whether another program holds the file open: busy anywhere, a sharing or a lock violation on
/// Windows (32, 33), as an indexer, a cloud client or an antivirus leaves it for a moment.
pub fn held(error: &io::Error, platform: Platform) -> bool {
    error.kind() == io::ErrorKind::ResourceBusy || (platform == Platform::Windows && matches!(error.raw_os_error(), Some(32 | 33)))
}

/// Windows' "access is denied" (5) on a rename: a file open inside the folder, more often than a right.
pub fn denied_on_windows(error: &io::Error, platform: Platform) -> bool {
    platform == Platform::Windows && error.raw_os_error() == Some(5)
}

/// Why photos were left out because their originals are not on disk.
pub fn why_gone(count: usize) -> String {
    trn(
        "its original cannot be found, its disk disconnected or the file moved. Nothing was changed.",
        "their originals cannot be found, their disk disconnected or the files moved. Nothing was changed.",
        count as u64,
    )
}

/// Why photos were left out, said beside others that went ahead: no "Nothing was changed".
pub fn why_unreachable(count: usize) -> String {
    trn(
        "its original cannot be found, its disk disconnected or the file moved.",
        "their originals cannot be found, their disk disconnected or the files moved.",
        count as u64,
    )
}

/// The one sentence a gesture says for the photos whose originals it could not reach.
pub fn left_out(count: usize) -> String {
    let head = trn("One photo was left out", "{n} photos were left out", count as u64);
    tr!("{head}: {why}", head = head, why = why_gone(count))
}

#[cfg(test)]
mod tests;
