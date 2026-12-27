//! A sheet covers the canvas's tools: with De-dust or Scratches held, their frame and tab are hidden by its card and
//! dimmed by its scrim as all that lies under it.

use oni_app::{Act, Confirm, PanelState, PanelTab, Scanning};
use slint::ComponentHandle;

use crate::common;

pub(crate) fn a_tool_s_frame_lies_under_every_sheet() {
    let Some(app) = crate::panel_bindings::opened("sheets-over-tools") else { return };
    let common::App { rig, shell, .. } = &app;
    let (w, ctl) = (&shell.window, shell.ctl.clone());
    for (size, usual) in [((1440, 900), "-1440"), ((1100, 680), "")] {
        rig.window.set_size(slint::PhysicalSize::new(size.0, size.1));
        for (tool, tab, name) in [(Act::Correction, PanelTab::Dedust, "dedust"), (Act::Scratches, PanelTab::Scratches, "scratches")] {
            let drawn = || {
                rig.settle();
                rig.drawn().1.iter().map(|p| p.0).collect::<Vec<u16>>()
            };
            let bare = drawn();
            ctl.act(tool);
            let held = drawn();
            assert_eq!(w.global::<PanelState>().get_tab(), tab);
            let ink = frame_ink(&bare, &held, size.0 as usize);
            for sheet in ["settings", "confirm", "scan"] {
                let show = |on: bool| match sheet {
                    "settings" if on => ctl.act(Act::Settings),
                    "settings" => rig.key("\u{1b}"),
                    "confirm" => w.global::<Confirm>().set_shown(on),
                    _ => w.global::<Scanning>().set_shown(on),
                };
                show(true);
                let over = drawn();
                println!("shot {}", rig.shot(&format!("{sheet}-over-{name}{usual}")).display());
                let through = ink.iter().filter(|at| over[**at] == held[**at]).count();
                assert_eq!(through, 0, "{name}: its frame drawn over the {sheet} sheet, of {} pixels", ink.len());
                show(false);
                // Twin: the sheet closed, the frame is whole again.
                let after = drawn();
                assert!(ink.iter().all(|at| after[*at] == held[*at]), "{name}: no frame once the {sheet} sheet is closed");
            }
            ctl.act(tool);
            rig.settle();
        }
    }
}

/// Where a tool held draws its frame's level edges: on each row, one ink on more than a third of the window's width where
/// the tool changed the pixels.
fn frame_ink(bare: &[u16], held: &[u16], wide: usize) -> Vec<usize> {
    let mut found = Vec::new();
    for (row, (was, is)) in bare.chunks(wide).zip(held.chunks(wide)).enumerate() {
        let moved: Vec<usize> = (0..wide).filter(|x| was[*x] != is[*x]).collect();
        let Some(ink) = moved.get(moved.len() / 2).map(|x| is[*x]) else { continue };
        let line: Vec<usize> = moved.into_iter().filter(|x| is[*x] == ink).collect();
        if line.len() > wide / 3 && line.windows(2).filter(|p| p[1] == p[0] + 1).count() > wide / 3 {
            found.extend(line.into_iter().map(|x| row * wide + x));
        }
    }
    assert!(!found.is_empty(), "the tool held draws a frame");
    found
}
