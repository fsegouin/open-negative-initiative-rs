//! What a refusal of the graphics card says, in the reader's language.

use oni_graph::Error;
use oni_i18n::tr;

/// Why a picture was not drawn: the graph's own words go to the log.
pub(crate) fn undrawn(error: Error) -> String {
    oni_library::refusal::logged(&error);
    said(&error).into()
}

/// `undrawn`'s words alone, for a caller that logs the error itself.
pub fn said(error: &Error) -> &'static str {
    match error {
        Error::NoAdapter(..) | Error::NoDevice(..) => tr("No graphics card ONI can use was found."),
        Error::Lost(..) => tr("the graphics card did not finish the image"),
        _ => tr("the image could not be drawn"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_of_the_graphics_card_is_told_without_the_graph_s_words() {
        let lost = || Error::Lost("map failed: BufferAsyncError".into());
        assert_eq!(undrawn(lost()), "the graphics card did not finish the image");
        assert_eq!(undrawn(Error::TooLarge), "the image could not be drawn");
        assert_eq!(undrawn(Error::NoAdapter("none".into())), "No graphics card ONI can use was found.");
        // Twin: the graph's own words are for the log.
        assert!(lost().to_string().contains("BufferAsyncError"));
    }
}
