//! What a person does with a field.

use gpui::{
    Entity, EntityInputHandler, Modifiers, MouseButton, MouseMoveEvent, Pixels, Point, Render,
    TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};

use super::*;

const QUESTION: &str = "¿Cuántos niños vinieron el último año?";

/// A page with one field that is narrower than its texts.
struct Page {
    field: Entity<Field>,
    show: fn(TextField) -> TextField,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let field = (self.show)(TextField::new(&self.field, "Pregunta").without_label());
        div()
            .size_full()
            .p(px(20.0))
            .child(div().w(px(240.0)).child(field))
    }
}

/// A field of a test, with the focus in it.
struct Desk<'a> {
    field: Entity<Field>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext, lines: Lines, longest: Option<usize>) -> Self {
        Self::made(cx, lines, longest, |field| field, |field| field)
    }

    fn made(
        cx: &'a mut TestAppContext,
        lines: Lines,
        longest: Option<usize>,
        finish: impl FnOnce(Field) -> Field,
        show: fn(TextField) -> TextField,
    ) -> Self {
        cx.update(|cx| {
            crate::testing::dress(cx);
            bind(cx);
        });
        let (page, cx) = cx.add_window_view(|window, cx| Page {
            field: cx.new(|cx| finish(Field::new(lines, longest, window, cx))),
            show,
        });
        let field = page.read_with(cx, |page, _| page.field.clone());
        let mut desk = Self { field, cx };
        desk.with(|field, window, cx| window.focus(&field.focus.clone(), cx));
        desk
    }

    fn one(cx: &'a mut TestAppContext, text: &str) -> Self {
        Self::new(cx, Lines::One, None).write(text)
    }

    fn several(cx: &'a mut TestAppContext, text: &str) -> Self {
        Self::new(cx, Lines::Several, None).write(text)
    }

    fn write(mut self, text: &str) -> Self {
        self.with(|field, _, cx| field.set_text(text, cx));
        self
    }

    fn with<T>(
        &mut self,
        act: impl FnOnce(&mut Field, &mut Window, &mut Context<Field>) -> T,
    ) -> T {
        let field = self.field.clone();
        let answer = self
            .cx
            .update(|window, cx| field.update(cx, |field, cx| act(field, window, cx)));
        self.cx.run_until_parked();
        answer
    }

    fn press(&mut self, keys: &str) -> &mut Self {
        self.cx.simulate_keystrokes(keys);
        self
    }

    fn text(&mut self) -> String {
        self.with(|field, _, _| field.text().to_owned())
    }

    fn selected(&mut self) -> String {
        self.with(|field, _, _| field.writing.selected().to_owned())
    }

    /// The text with `|` where the cursor is.
    fn cursor(&mut self) -> String {
        self.with(|field, _, _| {
            let (before, after) = field.text().split_at(field.writing.head());
            format!("{before}|{after}")
        })
    }

    /// The point of the window in the middle of the letter where a text starts.
    fn point_of(&mut self, part: &str) -> Point<Pixels> {
        self.with(|field, _, _| {
            let position = field.text().find(part).unwrap();
            let shown = field.shown.borrow();
            shown.origin() + shown.rows.place(position) + point(px(2.0), px(5.0))
        })
    }

    fn click(&mut self, place: Point<Pixels>, count: usize, modifiers: Modifiers) {
        self.cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: place,
            modifiers,
            click_count: count,
            first_mouse: false,
        });
    }

    fn drag(&mut self, place: Point<Pixels>) {
        self.cx.simulate_event(MouseMoveEvent {
            position: place,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::default(),
        });
    }

    fn release(&mut self, place: Point<Pixels>) {
        self.cx
            .simulate_mouse_up(place, MouseButton::Left, Modifiers::default());
    }

    fn scroll(&mut self) -> Point<Pixels> {
        self.with(|field, _, _| field.shown.borrow().scroll)
    }
}

#[gpui::test]
fn a_person_writes_and_corrects(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "");
    desk.cx.simulate_input("El niño comió piña");
    assert_eq!(desk.text(), "El niño comió piña");
    desk.press("backspace backspace");
    assert_eq!(desk.cursor(), "El niño comió pi|");
    desk.press("ctrl-backspace");
    assert_eq!(desk.cursor(), "El niño comió |");
    desk.press("home delete");
    assert_eq!(desk.cursor(), "|l niño comió ");
    desk.press("ctrl-delete");
    assert_eq!(desk.cursor(), "| niño comió ");
    desk.press("shift-end backspace");
    assert_eq!(desk.text(), "");
    desk.press("backspace delete ctrl-backspace");
    assert_eq!(desk.text(), "");
}

#[gpui::test]
fn the_arrows_go_by_letter_and_word(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "el último año");
    let steps = [
        ("left", "el último añ|o"),
        ("left", "el último a|ño"),
        ("ctrl-left", "el último |año"),
        ("ctrl-left", "el |último año"),
        ("right", "el ú|ltimo año"),
        ("ctrl-right", "el último| año"),
        ("home", "|el último año"),
        ("left", "|el último año"),
        ("ctrl-end", "el último año|"),
        ("right", "el último año|"),
        ("ctrl-home", "|el último año"),
        ("end", "el último año|"),
    ];
    for (key, expected) in steps {
        desk.press(key);
        assert_eq!(desk.cursor(), expected, "after {key}");
    }
}

#[gpui::test]
fn shift_selects_and_an_arrow_leaves_the_selection(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "el último año");
    desk.press("shift-left shift-left");
    assert_eq!(desk.selected(), "ño");
    desk.press("ctrl-shift-left ctrl-shift-left");
    assert_eq!(desk.selected(), "último año");
    desk.press("ctrl-shift-right");
    assert_eq!(desk.selected(), " año");
    desk.press("left");
    assert_eq!(desk.cursor(), "el último| año");
    desk.press("shift-home");
    assert_eq!(desk.selected(), "el último");
    desk.press("right");
    assert_eq!(desk.cursor(), "el último| año");
    desk.press("ctrl-shift-end");
    assert_eq!(desk.selected(), " año");
    desk.press("ctrl-a");
    assert_eq!(desk.selected(), "el último año");
    desk.press("ctrl-end ctrl-shift-home");
    assert_eq!(desk.selected(), "el último año");
}

#[gpui::test]
fn the_clipboard_takes_and_gives_text(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "precio del día");
    let clipboard = |desk: &Desk| desk.cx.read_from_clipboard().and_then(|item| item.text());
    desk.press("ctrl-c");
    assert_eq!(
        clipboard(&desk),
        None,
        "without a selection nothing changes"
    );
    desk.press("ctrl-shift-left ctrl-c");
    assert_eq!(clipboard(&desk).as_deref(), Some("día"));
    desk.press("ctrl-home ctrl-v");
    assert_eq!(desk.cursor(), "día|precio del día");
    desk.press("ctrl-shift-right ctrl-x");
    assert_eq!(desk.cursor(), "día| del día");
    desk.press("end shift-insert");
    assert_eq!(desk.text(), "día del díaprecio");
    desk.press("ctrl-a shift-delete ctrl-insert");
    assert_eq!(clipboard(&desk).as_deref(), Some("día del díaprecio"));
    assert_eq!(desk.text(), "");
    let copied = ClipboardItem::new_string("Hotel\r\nPlaya\t1\u{0}\r\n".to_owned());
    desk.cx.write_to_clipboard(copied);
    desk.press("ctrl-v");
    assert_eq!(desk.text(), "Hotel Playa 1");
}

#[gpui::test]
fn undo_and_redo(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "");
    desk.cx.simulate_input("uno dos");
    desk.press("ctrl-z");
    assert_eq!(desk.text(), "uno ");
    desk.press("ctrl-z");
    assert_eq!(desk.text(), "");
    desk.press("ctrl-shift-z ctrl-y ctrl-y");
    assert_eq!(desk.text(), "uno dos");
}

#[gpui::test]
fn a_text_with_several_lines(cx: &mut TestAppContext) {
    let mut desk = Desk::several(cx, "");
    desk.cx.simulate_input("uno");
    desk.press("enter");
    desk.cx.simulate_input("dos y dos");
    desk.press("shift-enter");
    desk.cx.simulate_input("tres");
    assert_eq!(desk.text(), "uno\ndos y dos\ntres");
    let steps = [
        ("up", "uno\ndos |y dos\ntres"),
        ("end", "uno\ndos y dos|\ntres"),
        ("up", "uno|\ndos y dos\ntres"),
        ("down", "uno\ndos y dos|\ntres"),
        ("down", "uno\ndos y dos\ntres|"),
        ("home", "uno\ndos y dos\n|tres"),
        ("down", "uno\ndos y dos\ntres|"),
        ("ctrl-home", "|uno\ndos y dos\ntres"),
        ("right", "u|no\ndos y dos\ntres"),
        ("up", "|uno\ndos y dos\ntres"),
    ];
    for (key, expected) in steps {
        desk.press(key);
        assert_eq!(desk.cursor(), expected, "after {key}");
    }
    desk.press("shift-down shift-down");
    assert_eq!(desk.selected(), "uno\ndos y dos\n");
}

#[gpui::test]
fn a_long_line_continues_in_the_next_row(cx: &mut TestAppContext) {
    let mut desk = Desk::several(cx, "Las noches de cada hotel en temporada alta");
    desk.press("ctrl-home end");
    let first = desk.cursor();
    assert!(first.len() > 10 && !first.ends_with('|'), "{first}");
    desk.press("down home");
    let second = desk.cursor();
    let (before, after) = second.split_once('|').unwrap();
    assert!(before.ends_with(' ') && !after.is_empty(), "{second}");
    desk.press("left");
    let end_of_first = desk.cursor();
    assert_eq!(end_of_first, first, "one letter before is in the row above");
}

#[gpui::test]
fn enter_and_tab_go_to_the_form(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "uno");
    desk.press("ctrl-a enter tab up down");
    assert_eq!(desk.text(), "uno");
    assert_eq!(desk.selected(), "uno");
}

#[gpui::test]
fn the_mouse_selects_by_letter_word_and_line(cx: &mut TestAppContext) {
    let mut desk = Desk::several(cx, "¿Cuántos niños\nvinieron el año?");
    let none = Modifiers::default();
    let place = desk.point_of("niños");
    desk.click(place, 1, none);
    assert_eq!(desk.cursor(), "¿Cuántos |niños\nvinieron el año?");
    let place = desk.point_of("el");
    desk.drag(place);
    assert_eq!(desk.selected(), "niños\nvinieron ");
    desk.release(place);
    let far = desk.point_of("Cuántos");
    desk.drag(far);
    assert_eq!(desk.selected(), "niños\nvinieron ", "the drag ended");

    let place = desk.point_of("ántos");
    desk.click(place, 2, none);
    assert_eq!(desk.selected(), "Cuántos");
    let place = desk.point_of("iños");
    desk.drag(place);
    assert_eq!(desk.selected(), "Cuántos niños");
    desk.release(place);

    let place = desk.point_of("inieron");
    desk.click(place, 3, none);
    assert_eq!(desk.selected(), "vinieron el año?");
    desk.release(place);

    let place = desk.point_of("Cu");
    desk.click(place, 1, none);
    desk.release(place);
    let place = desk.point_of(" niños");
    desk.click(place, 1, Modifiers::shift());
    assert_eq!(desk.selected(), "Cuántos");
}

#[gpui::test]
fn a_word_selection_can_go_back(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "uno dos tres");
    let place = desk.point_of("os");
    desk.click(place, 2, Modifiers::default());
    let place = desk.point_of("no");
    desk.drag(place);
    assert_eq!(desk.selected(), "uno dos");
    // The mouse can leave the field.
    desk.drag(point(px(900.0), px(900.0)));
    assert_eq!(desk.selected(), "dos tres");
}

#[cfg(target_os = "linux")]
#[gpui::test]
fn the_middle_button_writes_the_selected_text(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "uno dos");
    desk.press("ctrl-shift-left");
    let place = desk.point_of("uno");
    desk.cx
        .simulate_mouse_down(place, MouseButton::Middle, Modifiers::default());
    assert_eq!(desk.text(), "dosuno dos");
}

#[gpui::test]
fn the_text_scrolls_inside(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, QUESTION);
    desk.press("end");
    assert!(desk.scroll().x > px(50.0));
    desk.press("home");
    assert_eq!(desk.scroll().x, px(0.0));
    let mut desk = desk.write("uno");
    desk.press("end");
    assert_eq!(desk.scroll().x, px(0.0));
}

#[gpui::test]
fn many_lines_scroll_inside(cx: &mut TestAppContext) {
    let text = vec!["línea"; 40].join("\n");
    let mut desk = Desk::several(cx, &text);
    desk.press("ctrl-home");
    assert_eq!(desk.scroll().y, px(0.0));
    desk.press("ctrl-end");
    let end = desk.scroll().y;
    assert!(end > px(100.0));
    let height = desk.with(|field, _, _| {
        let shown = field.shown.borrow();
        shown.bounds.size.height / shown.rows.height()
    });
    assert!((height - f32::from(*ROWS.end())).abs() < 0.1, "{height}");
    let place = desk.with(|field, _, _| field.shown.borrow().bounds.center());
    desk.cx.simulate_event(ScrollEvent {
        position: place,
        delta: gpui::ScrollDelta::Lines(point(0.0, 2.0)),
        ..ScrollEvent::default()
    });
    assert!(desk.scroll().y < end);
}

#[gpui::test]
fn an_accent_that_waits_for_its_letter(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "");
    desk.cx.simulate_input("caf");
    desk.with(|field, window, cx| {
        field.replace_and_mark_text_in_range(None, "´", None, window, cx);
        assert_eq!(field.text(), "caf´");
        assert_eq!(field.marked_text_range(window, cx), Some(3..4));
        field.replace_text_in_range(None, "é", window, cx);
        assert_eq!(field.marked_text_range(window, cx), None);
    });
    assert_eq!(desk.cursor(), "café|");
    desk.press("ctrl-z");
    assert_eq!(desk.text(), "");
}

#[gpui::test]
fn an_input_method_changes_its_text(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "👩 ");
    desk.with(|field, window, cx| {
        field.replace_and_mark_text_in_range(None, "にほん", Some(1..3), window, cx);
        let selection = field.selected_text_range(false, window, cx).unwrap();
        assert_eq!(selection.range, 4..6, "the system counts in UTF-16");
        let place = field.bounds_for_range(3..3, Bounds::default(), window, cx);
        assert!(place.is_some_and(|place| place.size.height > px(0.0)));
        let mut adjusted = None;
        let text = field.text_for_range(0..3, &mut adjusted, window, cx);
        assert_eq!(text.as_deref(), Some("👩 "));
    });
    // A key of the cursor keeps what is written.
    desk.press("home");
    assert_eq!(desk.cursor(), "|👩 にほん");
    desk.with(|field, window, cx| assert_eq!(field.marked_text_range(window, cx), None));
}

#[gpui::test]
fn a_text_that_nobody_can_change(cx: &mut TestAppContext) {
    let mut desk =
        Desk::made(cx, Lines::One, None, Field::read_only, |field| field).write("clave larga");
    desk.cx.simulate_input("x");
    desk.press("backspace delete ctrl-shift-left ctrl-x ctrl-v ctrl-z");
    assert_eq!(desk.text(), "clave larga");
    let copied = desk.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("larga"));
}

#[gpui::test]
fn a_text_has_a_limit(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx, Lines::One, Some(4));
    desk.cx.simulate_input("mañana");
    assert_eq!(desk.text(), "maña");
}

#[gpui::test]
fn only_a_person_makes_a_change(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "");
    let changes = Rc::new(RefCell::new(0));
    let count = changes.clone();
    let field = desk.field.clone();
    let _listener = desk.cx.update(|_, cx| {
        cx.subscribe(&field, move |_, event: &FieldEvent, _| {
            *count.borrow_mut() += usize::from(*event == FieldEvent::Changed);
        })
    });
    desk.with(|field, _, cx| field.set_text("uno", cx));
    desk.press("left ctrl-a ctrl-c");
    assert_eq!(*changes.borrow(), 0);
    desk.press("backspace backspace");
    assert_eq!(*changes.borrow(), 1, "the second key had nothing to remove");
}

#[gpui::test]
fn the_cursor_rests_when_nobody_writes(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "uno");
    desk.press("left");
    let is_visible = |desk: &mut Desk| desk.with(|field, _, _| field.is_cursor_visible);
    assert!(is_visible(&mut desk));
    desk.cx.executor().advance_clock(BLINK);
    desk.cx.run_until_parked();
    assert!(!is_visible(&mut desk));
    for _ in 0..BLINKS {
        desk.cx.executor().advance_clock(BLINK);
        desk.cx.run_until_parked();
    }
    assert!(is_visible(&mut desk));
    let is_over = desk.with(|field, _, _| field.blink.as_ref().is_some_and(Task::is_ready));
    assert!(is_over, "a window that nobody uses does not draw");
}

#[gpui::test]
fn a_screen_reader_reads_the_field(cx: &mut TestAppContext) {
    let error = |field: TextField| field.error(Some("Falta el mes".into()));
    let mut desk =
        Desk::made(cx, Lines::Several, None, |field| field, error).write("Año nuevo\nen la playa");
    desk.cx.simulate_accessibility_activation();
    desk.press("shift-left");
    let tree = desk
        .cx
        .update(|window, _| window.debug_a11y_tree_json())
        .unwrap();
    for part in [
        "Pregunta",
        "MultilineTextInput",
        "Falta el mes",
        "Año nuevo\\n",
        "en la playa",
    ] {
        assert!(tree.contains(part), "{part} is not in {tree}");
    }
    desk.with(|field, _, _| {
        let spoken = field.spoken.borrow();
        let place = |position| spoken.place(position).unwrap();
        // `ñ` has two bytes and is one letter.
        assert_eq!(place(3).character_index, 2);
        assert_eq!(place(0).node, place(9).node);
        assert_ne!(place(9).node, place(12).node);
    });
}

#[gpui::test]
fn a_screen_reader_moves_the_selection(cx: &mut TestAppContext) {
    let long = "año ".repeat(200);
    let mut desk = Desk::one(cx, &long);
    desk.cx.simulate_accessibility_activation();
    desk.press("home");
    desk.with(|field, window, cx| {
        let selection = {
            let spoken = field.spoken.borrow();
            let place = |position| spoken.place(position).unwrap();
            gpui::accesskit::TextSelection {
                anchor: place(5),
                focus: place(505),
            }
        };
        let data = ActionData::SetTextSelection(selection);
        field.on_request(Request::SetTextSelection, Some(&data), window, cx);
        assert_eq!(field.writing.selection(), 5..505);
        let data = ActionData::Value("nuevo".into());
        field.on_request(Request::SetValue, Some(&data), window, cx);
    });
    assert_eq!(desk.text(), "nuevo");
}

#[gpui::test]
fn a_screen_reader_learns_where_the_letters_are(cx: &mut TestAppContext) {
    let mut desk = Desk::several(cx, "año\nmes");
    desk.cx.simulate_accessibility_activation();
    desk.press("left");
    desk.with(|field, _, _| {
        let (spoken, shown) = (field.spoken.borrow(), field.shown.borrow());
        let node = |position| spoken.node_at(position, &shown, field.text()).unwrap();
        let (first, second) = (node(0), node(5));
        // A reader ignores the places of a text without a direction.
        assert!(first.text_direction().is_some());
        let (places, widths) = (first.character_positions(), first.character_widths());
        let (places, widths) = (places.unwrap(), widths.unwrap());
        assert_eq!(places[0], 0.0);
        assert_eq!(places[1], widths[0]);
        assert_eq!(first.bounds().unwrap().y1, second.bounds().unwrap().y0);
    });
}

#[gpui::test]
fn a_screen_reader_reads_the_example_of_an_empty_field(cx: &mut TestAppContext) {
    let example = |field: TextField| field.placeholder("Noches por mes");
    let mut desk = Desk::made(cx, Lines::One, None, |field| field, example);
    desk.cx.simulate_accessibility_activation();
    desk.press("home");
    let tree = desk.cx.update(|window, _| window.debug_a11y_tree_json());
    assert!(tree.unwrap().contains("Noches por mes"));
    assert_eq!(desk.text(), "", "the example is not a value");
}

#[gpui::test]
fn a_click_on_old_letters_does_not_stop_the_app(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "niños y niñas");
    let end = desk.point_of("s y") + point(px(300.0), px(0.0));
    desk.with(|field, window, cx| {
        // No frame comes between the new text and the mouse.
        field.set_text("añ", cx);
        let press = |place, count| MouseDownEvent {
            button: MouseButton::Left,
            position: place,
            modifiers: Modifiers::default(),
            click_count: count,
            first_mouse: false,
        };
        for count in 1..=3 {
            field.on_press(&press(end, count), window, cx);
            field.drag_to(end, window, cx);
        }
        assert_eq!(field.writing.selected(), "añ");
        assert_eq!(field.character_index_for_point(end, window, cx), Some(2));
        field.on_move(&Move(To::RowEnd), window, cx);
        field.on_remove(&Remove(To::RowStart), window, cx);
        assert_eq!(field.text(), "");
    });
}

#[gpui::test]
fn an_input_method_without_a_text_keeps_the_selection(cx: &mut TestAppContext) {
    let mut desk = Desk::one(cx, "uno");
    desk.press("ctrl-a");
    desk.with(|field, window, cx| {
        field.replace_and_mark_text_in_range(None, "", None, window, cx);
        field.replace_text_in_range(None, "", window, cx);
    });
    assert_eq!(desk.selected(), "uno");
}

#[gpui::test]
fn the_form_learns_that_a_part_did_not_fit(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx, Lines::One, Some(2));
    let seen = Rc::new(RefCell::new(String::new()));
    let last = seen.clone();
    let field = desk.field.clone();
    let _listener = desk.cx.update(|_, cx| {
        cx.subscribe(&field, move |field, _: &FieldEvent, cx| {
            field.read(cx).text().clone_into(&mut last.borrow_mut());
        })
    });
    desk.with(|field, window, cx| {
        field.replace_and_mark_text_in_range(None, "にほん", None, window, cx);
    });
    assert_eq!(*seen.borrow(), "にほん");
    desk.press("home");
    assert_eq!(*seen.borrow(), "にほ");
}

const SECRET: &str = "4f1c 88a0 5d2e";

fn a_secret(cx: &mut TestAppContext) -> Desk<'_> {
    cx.update(|cx| {
        crate::testing::dress(cx);
        bind(cx);
    });
    let (page, cx) = cx.add_window_view(|window, cx| Page {
        field: cx.new(|cx| Field::secret(Lines::One, 40, window, cx)),
        show: |field| field,
    });
    let field = page.read_with(cx, |page, _| page.field.clone());
    let mut desk = Desk { field, cx };
    desk.with(|field, window, cx| window.focus(&field.focus.clone(), cx));
    desk
}

#[gpui::test]
fn a_secret_reaches_no_screen_reader_and_no_input_method(cx: &mut TestAppContext) {
    let mut desk = a_secret(cx);
    desk.cx.simulate_accessibility_activation();
    desk.cx.simulate_input(SECRET);
    desk.cx.run_until_parked();
    let tree = desk.cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.unwrap();
    assert!(tree.contains("PasswordInput"));
    assert!(!tree.contains("4f1c") && !tree.contains("5d2e"), "{tree}");
    desk.with(|field, window, cx| {
        assert_eq!(field.text(), SECRET);
        let text = field.text_for_range(0..4, &mut None, window, cx);
        assert_eq!(text, None);
    });
}

#[gpui::test]
fn a_secret_has_no_history_and_does_not_go_to_other_programs(cx: &mut TestAppContext) {
    let mut desk = a_secret(cx);
    #[cfg(target_os = "linux")]
    desk.cx.update(|_, cx| {
        cx.write_to_primary(ClipboardItem::new_string("before".to_owned()));
    });
    desk.cx.simulate_input(SECRET);
    desk.press("ctrl-a");
    #[cfg(target_os = "linux")]
    assert_eq!(
        desk.cx
            .update(|_, cx| cx.read_from_primary())
            .and_then(|item| item.text()),
        Some("before".to_owned())
    );
    desk.press("backspace");
    desk.press("ctrl-z");
    desk.with(|field, _, _| assert_eq!(field.text(), ""));
}
