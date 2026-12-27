//! The project's site is reached by the hand's gestures alone: its manual, its contest and a report sent.
//! No other of its addresses lies in the app, so a launch looks for no update and counts for nothing.

use std::path::{Path, PathBuf};

const SITE: &str = "https://open-negative-initiative.com";
/// The addresses a gesture opens or posts to; the site alone is what the manual's are built on.
const BY_HAND: [&str; 3] = ["", "/contest", "/report"];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() {
            sources(&entry, found);
        } else if entry.extension().is_some_and(|e| e == "rs" || e == "slint") && entry.file_name().is_some_and(|n| n != "tests.rs") {
            found.push(entry);
        }
    }
}

/// What follows the site's name wherever `text` writes it, up to the end of the word.
fn addresses(text: &str) -> Vec<String> {
    let after = text.split(SITE).skip(1);
    after.map(|rest| rest.chars().take_while(|c| !c.is_whitespace() && !"\"'<>`)?#".contains(*c)).collect()).collect()
}

#[test]
fn the_app_knows_no_address_of_the_site_but_those_a_hand_reaches() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for krate in ["oni-app/src", "oni-ui/ui", "oni-core/src", "oni-library/src"] {
        sources(&crates.join(krate), &mut files);
    }
    let mut met = std::collections::BTreeSet::new();
    for file in &files {
        for address in addresses(&std::fs::read_to_string(file).unwrap()) {
            assert!(BY_HAND.contains(&address.as_str()), "{}: {SITE}{address} is no gesture's", file.display());
            met.insert(address);
        }
    }
    assert_eq!(met.len(), BY_HAND.len(), "each address a hand reaches is still read: {met:?}");
    // Twin: a feed's address is told from them.
    assert_eq!(addresses(&format!("const FEED: &str = \"{SITE}/appcast.xml\";")), ["/appcast.xml"]);
    assert!(!BY_HAND.contains(&"/appcast.xml"));
}
