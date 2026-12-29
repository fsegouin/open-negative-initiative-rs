use super::*;
use std::sync::Mutex;

static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn log(words: &str) {
    LOGGED.lock().unwrap().push(words.into());
}

fn in_log(words: &str) -> bool {
    LOGGED.lock().unwrap().iter().any(|line| line.contains(words))
}

#[test]
fn an_error_with_no_words_of_oni_s_is_told_by_its_number_and_logged_whole() {
    log_to(log);
    // Input/output error: no kind of its own in the standard library.
    let failing = || io::Error::from_raw_os_error(5);
    #[cfg(unix)]
    {
        assert_eq!(cause(&failing()), "the system gave error 5");
        assert_eq!(said(&Error::Io(failing())), "Not saved: the system gave error 5.");
        assert!(in_log(&failing().to_string()), "the system's words are in the log");
    }
    let foreign = io::Error::other("invalid type: map, expected a string");
    assert_eq!(cause(&foreign), "an unexpected error happened");
    assert!(in_log("invalid type: map"));
    assert_eq!(cause(&io::Error::new(ErrorKind::InvalidData, "stream did not contain valid UTF-8")), "its file is damaged");
    // Twin: the bare error speaks the library's words, which no catalogue holds.
    assert_ne!(cause(&failing()), failing().to_string());
}

#[test]
fn oni_s_own_words_reach_the_reader_as_they_are() {
    let words = "The original cannot be found.";
    let carried = own(ErrorKind::NotFound, words);
    assert_eq!((cause(&carried), unread(&carried)), (words.into(), words.into()));
    assert_eq!(said(&Error::Io(carried)), words);
    // Twin: the same words carried by an error of another's are told by its kind.
    assert_eq!(cause(&io::Error::new(ErrorKind::NotFound, words)), "it is no longer there");
}

#[test]
fn a_settings_file_that_does_not_read_is_told_without_the_parser_s_words() {
    log_to(log);
    let codec = || Error::Codec(oni_settings::document::Failure::Malformed("missing field `density` at line 3".into()));
    assert_eq!(said(&codec()), "The photo's settings file cannot be read: it is left as it is.");
    assert!(in_log("missing field `density`"));
    // Twin: the error itself says the parser's words.
    assert!(codec().to_string().contains("density"));
}

#[test]
fn a_file_refused_to_a_read_is_not_told_as_a_write() {
    let denied = io::Error::from(ErrorKind::PermissionDenied);
    assert_eq!(unread(&denied), "ONI is not allowed to read it");
    // Twin: the same refusal of a write.
    assert_eq!(cause(&denied), "it cannot be written to");
}

#[test]
fn the_index_s_refusals_are_told_in_the_disk_s_words() {
    log_to(log);
    let refused = |code: i32| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), Some("database or disk is full".into()));
    for (code, told) in [
        (rusqlite::ffi::SQLITE_FULL, "the disk is full"),
        (rusqlite::ffi::SQLITE_READONLY, "its disk is read-only"),
        (rusqlite::ffi::SQLITE_BUSY, "another app is using it"),
        (rusqlite::ffi::SQLITE_CORRUPT, "it cannot be written to"),
    ] {
        assert_eq!(index_cause(&refused(code)), told);
    }
    // Twin: the library's own words are not those told.
    assert_ne!(index_cause(&refused(rusqlite::ffi::SQLITE_FULL)), refused(rusqlite::ffi::SQLITE_FULL).to_string());
}

#[test]
fn settings_that_could_not_be_read_are_not_told_as_a_write() {
    log_to(log);
    let denied = || Error::Io(ErrorKind::PermissionDenied.into());
    assert_eq!(said_unread(&denied()), "Settings not read: ONI is not allowed to read it.");
    assert_eq!(unread_part(&denied()), "ONI is not allowed to read it");
    // Twin: the same refusal of a save.
    assert_eq!(said(&denied()), "Not saved: it cannot be written to.");
}

#[test]
fn a_part_of_a_sentence_carries_no_stop_of_its_own() {
    log_to(log);
    let codec = Error::Codec(oni_settings::document::Failure::NotAnObject);
    assert_eq!(unread_part(&codec), "its settings file cannot be read");
    let held = Error::Held(Refusal::CameraUnknown);
    let away = Error::Held(Refusal::Away);
    for error in [&codec, &held, &away, &Error::Newer, &Error::TooLong, &Error::Unreachable] {
        assert!(!unread_part(error).ends_with('.'), "{error:?}");
        // Twin: `said` is a sentence, which another cannot hold.
        assert!(said(error).ends_with('.'), "{error:?}");
    }
}

/// How many lines of the log hold `words`.
fn lines(words: &str) -> usize {
    LOGGED.lock().unwrap().iter().filter(|line| line.contains(words)).count()
}

#[test]
fn a_refusal_told_in_plain_words_is_logged_once_in_the_system_s() {
    log_to(log);
    for kind in [
        ErrorKind::ResourceBusy,
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::AlreadyExists,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::StorageFull,
        ErrorKind::InvalidFilename,
        ErrorKind::InvalidData,
        ErrorKind::Other,
    ] {
        let refused = |by: &str| io::Error::new(kind, format!("{by} refused as {kind:?}"));
        let told = [cause(&refused("a write")), unread(&refused("a read"))];
        assert_eq!(["a write", "a read"].map(|by| lines(&format!("{by} refused as {kind:?}"))), [1, 1], "{told:?}");
        // Twin: the words alone log nothing, and are the same.
        assert_eq!((cause_alone(&refused("a logged write")), lines(&format!("a logged write refused as {kind:?}"))), (told[0].clone(), 0));
    }
    cause(&own(ErrorKind::PermissionDenied, "words of ONI's own"));
    assert_eq!(lines("words of ONI's own"), 0, "the reader is shown them");
}

#[test]
fn settings_held_back_and_an_index_refused_are_logged_once_in_their_own_words() {
    log_to(log);
    let held = |by: &str| Error::Held(Refusal::Unwritable(format!("{by} sealed")));
    assert!(!said(&held("a save")).contains("sealed") && !unread_part(&held("an opening")).contains("sealed"));
    assert_eq!((lines("a save sealed"), lines("an opening sealed")), (1, 1));
    index_cause(&rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY), Some("an index sealed".into())));
    assert_eq!(lines("an index sealed"), 1);
    // Twin: a refusal ONI words itself has none of another's to log.
    said(&Error::Newer);
    assert_eq!(lines(&Error::Newer.to_string()), 0);
}
