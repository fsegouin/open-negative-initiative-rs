//! A patch is named after the scratches repaired under it: a speck after all of them, a scratch's part after those
//! before it, so a patch cut on film those scratches have left is made again, and one no change reaches keeps its file.

use oni_pipeline::corrections::PatchKey;
use oni_settings::cg::Point;
use oni_settings::frame::{Correction, Scratch};
use oni_settings::id::Id;
use oni_settings::{ConversionMode, PipelineSettings, Reading};

fn scratch(row: f64) -> Scratch {
    Scratch::new((0..=10).map(|i| Point::new(f64::from(i) / 10.0, row)).collect(), [0.4; 3])
}

#[test]
fn a_patch_is_named_after_the_scratches_repaired_under_it() {
    let bare = PipelineSettings::rest(ConversionMode::Negative, true);
    let speck = Correction { id: Id::new(), stroke: vec![Point::new(0.5, 0.5)], radius: 6.0, gesture: None };
    let (a, b) = (scratch(0.3), scratch(0.31));
    let (a_part, b_part) = (a.parts().next().unwrap(), b.parts().next().unwrap());
    let with = |scratches: Vec<Scratch>| PipelineSettings { scratches, ..bare.clone() };
    let key = PatchKey::of;
    // With no scratch, the decode's reading alone, as every patch was named before.
    assert_eq!(key(&bare, &speck), PatchKey { id: speck.id, reading: Reading::of(&bare).stamp() });
    // A speck is named after every scratch; twin: with none it keeps its name.
    let (one, both) = (with(vec![a.clone()]), with(vec![a.clone(), b.clone()]));
    assert!(key(&one, &speck) != key(&bare, &speck) && key(&both, &speck) != key(&one, &speck));
    // A scratch's part is named after those before it: a later one leaves it, one taken away before it renames it.
    assert_eq!(key(&both, &a_part), key(&one, &a_part));
    assert_eq!(key(&one, &a_part).reading, Reading::of(&bare).stamp());
    assert_ne!(key(&both, &b_part), key(&with(vec![b.clone()]), &b_part));
    // Twin: the same two in the other order name both again.
    let turned = with(vec![b.clone(), a.clone()]);
    assert!(key(&turned, &a_part) != key(&both, &a_part) && key(&turned, &b_part) != key(&both, &b_part));
}

#[test]
fn a_hairs_patches_and_those_cut_over_it_are_named_after_what_repairs_hairs() {
    let speck = Correction { id: Id::new(), stroke: vec![Point::new(0.5, 0.5)], radius: 6.0, gesture: None };
    let hair = Scratch { hair: true, ..scratch(0.3) };
    let named = |one: &Scratch| {
        let s = PipelineSettings { scratches: vec![one.clone()], ..PipelineSettings::rest(ConversionMode::Negative, true) };
        [PatchKey::of(&s, &one.parts().next().unwrap()), PatchKey::of(&s, &speck)]
    };
    let bare = Reading::of(&PipelineSettings::rest(ConversionMode::Negative, true)).stamp();
    let (own, over) = (named(&hair), named(&Scratch { hair: false, ..hair.clone() }));
    assert!(own[0].reading != bare && own[1].reading != over[1].reading);
    // Twin: a scratch's own part keeps the reading alone, as hairs' repair has no say in it.
    assert_eq!(over[0].reading, bare);
}
