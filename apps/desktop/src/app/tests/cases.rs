//! The difficult files of the laboratory, each one on the page of the file.

use guild_app::{FileView, Language};
use guild_data::{Choices, DataFile, Need};
use guild_lab::files::{cases, study};
use serde_json::Value;

use super::file::{at_step, choose, file, written};
use super::findings::tree;
use super::*;
use crate::file::Step;
use crate::texts::faults::fault;
use crate::texts::findings::finding as sentence;

/// Everything that a screen reader gets from the window.
fn said(tree: &Value) -> String {
    let nodes = tree["nodes"].as_object().unwrap();
    let texts = nodes.values().flat_map(|node| {
        let (label, value) = (&node["aria"]["label"], &node["aria"]["value"]);
        label.as_str().into_iter().chain(value.as_str())
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// Whether the person still has to do something about the file.
fn has_open(file: &FileView) -> bool {
    let is_open = |view: &guild_app::FindingView| view.need != Need::Nothing && !view.is_confirmed;
    file.findings.iter().any(is_open)
}

#[gpui::test]
fn every_difficult_file_opens_and_each_finding_has_its_sentence(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let study = study();
    let (mut read, mut refused, mut ready) = (0, 0, 0);
    for (number, case) in cases().iter().enumerate() {
        let name = case.name;
        let mut cx = cx.new_app();
        let core = Example::new(Start::Usual, guild_app::Preferences::default());
        let (shell, cx) = with_core(core.asking(study.clone()), &mut cx);
        shell.update(cx, |shell, cx| {
            shell.open(View::File(Example::undecided()), cx);
        });
        cx.run_until_parked();
        choose(
            Some(written(&folder, &format!("{number}.dat"), case.file())),
            cx,
        );
        let mut page = said(&tree(cx));

        let Some(file) = file(&shell, cx) else {
            // The page says why the app cannot read the file.
            let reason = DataFile::open(case.file(), &Choices::default()).err();
            let reason = reason.unwrap_or_else(|| panic!("{name}: no file and no reason"));
            let reason = fault(Language::En, &Fault::File { reason }).in_sight();
            assert!(page.contains(&*reason), "{name}: {reason} in {page}");
            refused += 1;
            continue;
        };
        read += 1;
        // Each step has a part of what the page says about the file.
        for step in Step::ALL {
            at_step(&shell, step, cx);
            page.push_str(&said(&tree(cx)));
        }
        for view in &file.findings {
            for language in [Language::En, Language::Es] {
                let sentence = sentence(language, &view.finding, &study, &file.columns);
                assert!(!sentence.trim().is_empty(), "{name}: {:?}", view.finding);
            }
            let sentence = sentence(Language::En, &view.finding, &study, &file.columns);
            assert!(page.contains(&*sentence), "{name}: {sentence} in {page}");
        }
        // A file that cannot go on says what the person has to do.
        assert_ne!(
            file.is_ready,
            has_open(&file),
            "{name}: {:?}",
            file.findings
        );
        ready += usize::from(file.is_ready);
        // The fields and the list of the study have their place on the page.
        for asked in ["Income", "Nights", "Region"] {
            assert!(page.contains(asked), "{name}: {asked} in {page}");
        }
    }
    // The laboratory has files of each kind, so each branch above runs.
    assert!(
        read > 0 && refused > 0 && ready > 0,
        "{read} {refused} {ready}"
    );
    assert!(ready < read);
}
