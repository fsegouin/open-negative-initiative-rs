//! A panic's words, which may quote any value the code held: what the log keeps of them.

use super::*;

/// A panic's words as the log keeps them: each value it quotes `<name>`, any of which may name something, but the
/// system's own message, which names nothing.
pub fn panicked(words: &str) -> String {
    const SYSTEMS: &str = "message: ";
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(at) = rest.find('"') {
        let (before, quoted) = rest.split_at(at);
        let end = quoted_end(quoted);
        out.push_str(before);
        out.push_str(if before.ends_with(SYSTEMS) { &quoted[..end] } else { "<name>" });
        rest = &quoted[end..];
    }
    out.push_str(rest);
    files_out(&spans_out(&out, &[oni_i18n::NAME_MARKS, ('\u{201c}', '\u{201d}'), ('\u{ab}', '\u{bb}'), ('\u{2018}', '\u{2019}')]))
}

/// Where the string `text` opens on its quote ends, a quote escaped inside it passed over; the text's end when none closes it.
fn quoted_end(text: &str) -> usize {
    let mut escaped = false;
    for (at, c) in text.char_indices().skip(1) {
        match c {
            '"' if !escaped => return at + 1,
            _ => escaped = c == '\\' && !escaped,
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_keeps_its_words_and_loses_the_names_it_quotes() {
        let place = "panicked at crates/oni-app/src/app/prepare.rs:119:5:\n";
        for (words, kept) in [
            (r#"called `Result::unwrap()` on an `Err` value: "Julie wedding""#, "called `Result::unwrap()` on an `Err` value: <name>"),
            (r#"the roll: "Julie \"the\" wedding" is open"#, "the roll: <name> is open"),
            ("the roll “Julie wedding” is open, Julie.nef too", "the roll <name> is open, <name> too"),
            (r#"thread: Os { code: 13, message: "Permission denied" }"#, r#"thread: Os { code: 13, message: "Permission denied" }"#),
            ("index out of bounds: the len is 3 but the index is 5", "index out of bounds: the len is 3 but the index is 5"),
        ] {
            assert_eq!(panicked(&format!("{place}{words}")), format!("{place}{kept}"));
        }
        // Twin: the pass every line takes masks paths and marked names alone.
        assert!(scrubbed(r#"on an `Err` value: "Julie wedding""#, "").contains("Julie"));
    }
}
