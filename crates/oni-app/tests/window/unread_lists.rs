//! The person's lists on a disk that refused to read them at the launch.

use crate::projects_tab::Hand;
use oni_app::Told;
use oni_library::collection::Collection;
use oni_library::project;
use slint::ComponentHandle;

/// Lists the disk refused at the launch, then reads again: what a hand changes since is told as not kept, over the
/// gesture's own notice, and the file keeps what it held.
pub(crate) fn a_change_to_a_list_unread_at_the_launch_is_told_as_not_kept() {
    let mut hand = Hand::new("unread", &[("Roll/A.tif", 0.3), ("Roll/B.tif", 0.6)]);
    let (a, b) = (hand.at("Roll/A.tif"), hand.at("Roll/B.tif"));
    let filed = |hand: &Hand| {
        hand.click(&a, false);
        hand.menu(&a, "New Project from", None);
        hand.click(&b, false);
        hand.menu(&b, "Add to Project", Some("Project 1"));
        let told = hand.told();
        hand.shell.window.global::<Told>().invoke_closed();
        hand.lib().invoke_camera_body_committed("Leica M6".into());
        hand.rig.pump();
        (told, hand.told())
    };
    hand.open("Roll");
    // Twin: lists that read keep the change, and nothing but the gesture is said.
    let (added, gear) = filed(&hand);
    assert_eq!(added, Some(("Add to Project".into(), "One photo added to “Project 1”.".into(), "Undo".into())));
    assert_eq!(gear, None);
    let support = hand.root.join("Support");
    let lists = [project::file_path(&support), Collection::file_path(&support)];
    let before = lists.each_ref().map(|list| std::fs::read(list).unwrap());
    // A folder standing there refuses the read as a disk does.
    for list in &lists {
        std::fs::rename(list, list.with_extension("aside")).unwrap();
        std::fs::create_dir(list).unwrap();
    }
    hand.shell = Hand::launch(&hand.root, Default::default());
    for list in &lists {
        std::fs::remove_dir(list).unwrap();
        std::fs::rename(list.with_extension("aside"), list).unwrap();
    }
    hand.open("Roll");
    let (added, gear) = filed(&hand);
    let said = |told: Option<(String, String, String)>, starts: &str| told.is_some_and(|t| t.0 == "Something Went Wrong" && t.1.starts_with(starts) && t.1.ends_with('.') && t.2.is_empty());
    assert!(said(added.clone(), "The projects could not be saved: projects.json cannot be read"), "{added:?}");
    assert!(said(gear.clone(), "Your gear could not be saved: collection.json cannot be read"), "{gear:?}");
    assert_eq!(lists.each_ref().map(|list| std::fs::read(list).unwrap()), before, "each file as it was");
}
