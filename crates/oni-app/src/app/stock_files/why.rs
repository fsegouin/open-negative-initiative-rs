//! Why a stock file is refused, in the reader's language; a field keeps the spelling the file gives it.

use oni_i18n::{named, tr};
use oni_settings::stocks::{Reason, Why};

/// The refusal's exact words for the log, the other file they name marked: bare, a name is masked from its last space on.
pub(super) fn exact(reason: &Reason) -> String {
    match &reason.why {
        Why::Taken { file, .. } => reason.replace(file.as_str(), &named(file)),
        _ => reason.to_string(),
    }
}

pub(super) fn said(why: &Why) -> String {
    match why {
        Why::NotJson { line } => tr!("it does not read as JSON from line {line} on", line = line),
        Why::LaterFormat => tr("its “format” is not one this version of ONI reads").into(),
        Why::Missing { field } => tr!("its “{field}” field is missing", field = field),
        Why::Unknown { field } => tr!("ONI knows no field called “{field}”", field = field),
        Why::Value { line } => tr!("ONI cannot use the value on line {line}", line = line),
        Why::Key { key } => tr!("the key “{key}” must hold 1 to 80 letters, digits or hyphens, and nothing else", key = key),
        Why::Text { field } => tr!("its “{field}” field is empty or longer than 120 characters", field = field),
        Why::Canister { file } => tr!("its canister “{file}” must be the name of an SVG beside it", file = named(file)),
        Why::EmptyMean => tr("its “mean_of” field names no film").into(),
        Why::Reference => tr("a number of its “reference” field is out of range").into(),
        Why::Dropped { key } => tr!("it replaces one of ONI's files without keeping its key “{key}”", key = key),
        Why::Taken { key, file } => tr!("{file} already uses the key “{key}”", key = key, file = named(file)),
        Why::Twice { key } => tr!("it uses the key “{key}” twice", key = key),
        Why::Undefined { key } => tr!("it names “{key}”, which no file defines", key = key),
        Why::NoReference { key } => tr!("its film “{key}” has no “reference” field", key = key),
        Why::Mean { key } => tr!("its “mean_of” field names “{key}”, which is not a colour film with dyes of its own", key = key),
        Why::Profile { key } => tr!("the profile of its film “{key}” cannot be used", key = key),
        Why::Look => tr("its “look” field cannot be used").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::stocks::file;

    #[test]
    fn a_refused_stock_file_is_told_in_words_not_in_the_reader_s_own() {
        for (bytes, told) in [
            ("{\"oni\": \"film\",\n nothing", "it does not read as JSON from line 2 on"),
            ("{\"oni\": \"film\"}", "its “format” field is missing"),
            ("{\"oni\": \"film\", \"format\": 99}", "its “format” is not one this version of ONI reads"),
            ("{\"oni\": \"lens\", \"format\": 1}", "ONI cannot use the value on line 1"),
        ] {
            let reason = file::read(bytes.as_bytes()).unwrap_err();
            assert_eq!(said(&reason.why), told);
            // Twin: the exact words, which the log keeps, are the library's own.
            assert_ne!(reason.to_string(), told);
        }
    }

    #[test]
    fn the_file_a_refusal_names_never_reaches_the_log() {
        let file = "Julie wedding.json";
        let reason = Reason::new(Why::Taken { key: "k".into(), file: file.into() }, format!("it defines the key \"k\", as {file} does"));
        assert_eq!(crate::anonymity::unnamed(&exact(&reason)), "it defines the key <name>, as <name> does");
        // Twin: the bare words keep the name up to its last space.
        assert!(crate::anonymity::unnamed(&reason).contains("Julie"));
    }
}
