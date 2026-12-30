//! Goes through each scene as a person with only a keyboard and as a screen reader.

use std::collections::HashMap;

use gpui::{Bounds, Pixels, Size, TestAppContext, VisualTestContext, px, size};
use guild_app::{Language, Percent, Preferences};
use serde_json::Value;

use super::{SCENES, Scene, Stage};
use crate::parts::focus::focused_place;
use crate::testing::{frames, keys};

/// The smallest window and the usual one.
const SIZES: [(f32, f32); 2] = [(800.0, 560.0), (1280.0, 800.0)];
/// Spanish, which has the longer texts, at the usual size and twice as large as with the largest text of the system. English at the usual size.
const LOOKS: [(Language, Percent); 3] = [
    (Language::Es, Percent(100)),
    (Language::Es, Percent(200)),
    (Language::En, Percent(100)),
];
/// Controls that a person uses, by the name of their role. Each one needs a name.
const CONTROLS: [&str; 16] = [
    "Button",
    "CheckBox",
    "ComboBox",
    "EditableComboBox",
    "ListBoxOption",
    "MenuItem",
    "MultilineTextInput",
    "PasswordInput",
    "RadioButton",
    "RadioGroup",
    "SearchInput",
    "Slider",
    "Switch",
    "Tab",
    "Table",
    "TextInput",
];
/// Parts that need a name too, so that a screen reader can tell them from others.
const NAMED: [&str; 5] = ["Dialog", "Image", "ListBox", "Menu", "TabList"];

/// What a screen reader gets.
struct Tree(Value);

impl Tree {
    fn of(cx: &mut VisualTestContext) -> Self {
        let text = cx.update(|window, _| window.debug_a11y_tree_json());
        Self(serde_json::from_str(&text.unwrap()).unwrap())
    }

    fn node(&self, id: &str) -> &Value {
        &self.0["nodes"][id]
    }

    /// The nodes in the order of reading.
    fn order(&self) -> Vec<&str> {
        self.inside(self.0["root"].as_str().unwrap())
    }

    /// A node and what is inside it, in the order of reading.
    fn inside<'a>(&'a self, id: &'a str) -> Vec<&'a str> {
        let mut order = Vec::new();
        let mut next = vec![id];
        while let Some(id) = next.pop() {
            order.push(id);
            let children = self.node(id)["children"].as_array();
            let children = children.into_iter().flatten().rev();
            next.extend(children.map(|child| child.as_str().unwrap()));
        }
        order
    }

    fn focus(&self) -> Option<&str> {
        self.0["gpui_focus"].as_str()
    }

    /// The open dialog.
    fn dialog(&self) -> Option<&str> {
        let mut order = self.order().into_iter();
        order.find(|id| role(self.node(id)) == "Dialog")
    }

    /// How many controls the tab key visits. An open dialog keeps the focus, so then only its own controls count.
    fn stops(&self) -> u64 {
        let Some(dialog) = self.dialog() else {
            return self.0["frame"]["tab_stop_count"].as_u64().unwrap();
        };
        let controls = self.inside(dialog).into_iter();
        // A control that does nothing now cannot have the focus.
        let takes_focus = |node: &Value| {
            let actions = node["aria"]["on_action"].as_array();
            actions.is_some_and(|actions| actions.iter().any(|action| action == "Focus"))
        };
        let controls = controls.filter(|id| {
            let node = self.node(id);
            CONTROLS.contains(&role(node)) && takes_focus(node)
        });
        controls.count().try_into().unwrap()
    }
}

fn role(node: &Value) -> &str {
    node["aria"]["role"].as_str().unwrap_or_default()
}

fn has_name(node: &Value) -> bool {
    let label = node["aria"]["label"].as_str();
    label.is_some_and(|label| !label.trim().is_empty())
}

fn open<'a>(
    scene: &Scene,
    language: Language,
    zoom: Percent,
    window: Size<Pixels>,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let look = Preferences {
        language: Some(language),
        zoom,
        ..Preferences::default()
    };
    cx.update(|cx| scene.prepare(look, cx)).unwrap();
    let (_, cx) = cx.add_window_view(|window, cx| Stage::new(scene, window, cx));
    cx.simulate_accessibility_activation();
    cx.simulate_resize(window);
    frames(cx);
    cx
}

/// Every part that needs a name has one.
fn check_names(tree: &Tree, at: &str) {
    for id in tree.order() {
        let node = tree.node(id);
        let role = role(node);
        if CONTROLS.contains(&role) || NAMED.contains(&role) {
            assert!(has_name(node), "{at}: a {role} has no name: {node}");
        }
    }
}

/// The tab key visits each control once, in the order of reading, and each one is visible then. A scene that starts with the focus in a control goes on from there, and after the last control once from the top. The key stops at nothing else. An open dialog does not let the focus out.
fn check_keyboard(window: Size<Pixels>, at: &str, cx: &mut VisualTestContext) {
    let tree = Tree::of(cx);
    let stops = tree.stops();
    let start = tree
        .focus()
        .and_then(|id| tree.order().iter().position(|&other| other == id));
    let inside = Bounds::new(gpui::point(px(0.0), px(0.0)), window);
    let mut seen = HashMap::new();
    let mut before = None;
    for stop in 0..stops {
        keys("tab", cx);
        frames(cx);
        let tree = Tree::of(cx);
        let id = tree
            .focus()
            .unwrap_or_else(|| panic!("{at}: stop {stop} is not in the tree of a screen reader"));
        let node = tree.node(id);
        let place = tree.order().iter().position(|&other| other == id);
        assert!(
            CONTROLS.contains(&role(node)),
            "{at}: the keyboard stops at something that is not a control: {node}"
        );
        assert_eq!(
            seen.insert(id.to_owned(), ()),
            None,
            "{at}: twice at {node}"
        );
        assert!(
            tree.dialog()
                .is_none_or(|dialog| tree.inside(dialog).contains(&id)),
            "{at}: behind the dialog: {node}"
        );
        let place = (place <= start, place);
        assert!(
            Some(place) > before,
            "{at}: not in the order of reading: {node}"
        );
        before = Some(place);
        let bounds = cx.update(|_, cx| focused_place(cx));
        let bounds = bounds.unwrap_or_else(|| panic!("{at}: no place for {node}"));
        assert!(
            inside.contains(&bounds.origin) && inside.contains(&bounds.bottom_right()),
            "{at}: outside of the window at {bounds:?}: {node}"
        );
    }
}

#[gpui::test]
fn every_scene_works_with_a_keyboard_and_a_screen_reader(cx: &mut TestAppContext) {
    for scene in SCENES {
        for (language, zoom) in LOOKS {
            for (width, height) in SIZES {
                let at = format!("{} at {width} with {zoom:?} in {language:?}", scene.name);
                let window = size(px(width), px(height));
                let mut cx = cx.new_app();
                let cx = open(scene, language, zoom, window, &mut cx);
                check_names(&Tree::of(cx), &at);
                check_keyboard(window, &at, cx);
            }
        }
    }
}

/// The widest layout of the images.
const WIDE: f32 = 1280.0;
/// The most that the page of a study takes before a person opens a part.
const CLOSED_STUDY: f32 = 1000.0;

/// The most that one step of the page of a file takes.
const FILE_STEP: f32 = 1200.0;

/// Checks the height of a scene in a wide window, from its title to the end of its main column.
fn check_height(name: &str, most: f32, cx: &mut TestAppContext) {
    let scene = SCENES.iter().find(|scene| scene.name == name).unwrap();
    let window = size(px(WIDE), px(2.0 * most));
    for language in [Language::En, Language::Es] {
        let mut cx = cx.new_app();
        let cx = open(scene, language, Percent::default(), window, &mut cx);
        let top = cx.debug_bounds("page-head").unwrap().top();
        let end = cx.debug_bounds("page-main").unwrap().bottom();
        assert!(
            end - top <= px(most),
            "{name} in {language:?}: {:?}",
            end - top
        );
    }
}

#[gpui::test]
fn a_study_with_every_part_closed_is_a_short_page(cx: &mut TestAppContext) {
    check_height("study-ready", CLOSED_STUDY, cx);
}

#[gpui::test]
fn each_step_of_a_file_is_a_short_page(cx: &mut TestAppContext) {
    for name in [
        "file-chosen",
        "file-reading",
        "file-read",
        "file-marked",
        "file-rows",
        "file-doubts",
        "file-choices",
        "file-ready",
    ] {
        check_height(name, FILE_STEP, cx);
    }
}

/// A narrow window with a large text: the action of each step stays in sight.
#[gpui::test]
fn the_bar_of_a_file_is_in_sight_in_a_narrow_window(cx: &mut TestAppContext) {
    let window = size(px(480.0), px(900.0));
    for scene in SCENES
        .iter()
        .filter(|scene| scene.name.starts_with("file-"))
    {
        let mut cx = cx.new_app();
        let cx = open(scene, Language::Es, Percent(200), window, &mut cx);
        if let Some(bar) = cx.debug_bounds("page-bar") {
            let main = cx.debug_bounds("page-main").unwrap();
            assert!(bar.bottom() <= window.height, "{}: {bar:?}", scene.name);
            assert!(bar.top() > main.top(), "{}: {bar:?}", scene.name);
        }
    }
}
