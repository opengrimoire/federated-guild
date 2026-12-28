//! Draws the text of a field, its selection and its cursor.

use std::panic::Location;

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity,
    GlobalElementId, Hsla, InspectorElementId, LayoutId, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Style, Window, fill, point, relative, size,
};

use super::Field;
use super::rows::{CURSOR, Rows};
use super::writing::Lines;

/// The colors of a text that a person changes.
#[derive(Clone, Copy)]
pub struct Colors {
    pub text: Hsla,
    pub placeholder: Hsla,
    pub selection: Hsla,
    pub cursor: Hsla,
}

/// The text of a field.
pub struct Letters {
    pub field: Entity<Field>,
    pub colors: Colors,
}

impl Element for Letters {
    type RequestLayoutState = ();
    /// The words that help while the field is empty.
    type PrepaintState = Option<Rows>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let field = self.field.read(cx);
        if field.writing.lines() == Lines::One {
            style.size.height = window.line_height().into();
            return (window.request_layout(style, None, cx), ());
        }
        let text = field.writing.text().to_owned();
        let visible = field.visible_rows.clone();
        let color = self.colors.text;
        // The layout is measured later, when the text style of the parents is not there.
        let text_style = window.text_style();
        let height = window.line_height();
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => None,
            });
            let rows = Rows::new(
                &text,
                None,
                color,
                width.map(|width| width - CURSOR),
                &text_style,
                window,
            );
            let whole = rows.size().height;
            let least = height * f32::from(*visible.start());
            let most = height * f32::from(*visible.end());
            size(width.unwrap_or_default(), whole.max(least).min(most))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Rows> {
        let text_style = window.text_style();
        self.field.update(cx, |field, _| {
            let width = match field.writing.lines() {
                Lines::One => None,
                Lines::Several => Some(bounds.size.width - CURSOR),
            };
            let writing = &field.writing;
            let unfinished = writing.unfinished();
            let rows = Rows::new(
                writing.text(),
                unfinished.as_ref(),
                self.colors.text,
                width,
                &text_style,
                window,
            );
            let help = writing.text().is_empty().then(|| {
                Rows::new(
                    &field.face.placeholder,
                    None,
                    self.colors.placeholder,
                    width,
                    &text_style,
                    window,
                )
            });
            field.show(rows, bounds, window.scale_factor());
            help
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        help: &mut Option<Rows>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let field = self.field.read(cx);
        let focus = field.focus.clone();
        let is_focused = focus.is_focused(window);
        let has_cursor = is_focused && window.is_window_active() && field.is_cursor_visible;
        let is_dragging = field.drag.is_some();
        let selection = field.writing.selection();
        let head = field.writing.head();
        let shown = field.shown.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let shown = shown.borrow();
            let origin = shown.origin();
            if is_focused && !selection.is_empty() {
                for area in shown.rows.areas(&selection) {
                    let area = Bounds::new(origin + area.origin, area.size);
                    window.paint_quad(fill(area, self.colors.selection));
                }
            }
            match help {
                Some(help) => help.paint(bounds.origin, window, cx),
                None => shown.rows.paint(origin, window, cx),
            }
            if has_cursor && selection.is_empty() {
                let place = origin + shown.rows.place(head);
                let cursor = Bounds::new(place, size(CURSOR, shown.rows.height()));
                window.paint_quad(fill(cursor, self.colors.cursor));
            }
        });
        if is_dragging {
            self.follow_mouse(window);
        }
    }
}

impl Letters {
    /// The mouse can leave the field while it selects.
    fn follow_mouse(&self, window: &mut Window) {
        let field = self.field.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            // The window can lose the end of a drag, for example when a dialog of the system opens.
            let is_pressed = event.pressed_button == Some(MouseButton::Left);
            // The field can close before the mouse moves.
            let _ = field.update(cx, |field, cx| {
                if is_pressed {
                    field.drag_to(event.position, window, cx);
                } else {
                    field.end_drag(cx);
                }
            });
        });
        let field = self.field.downgrade();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase.capture() && event.button == MouseButton::Left {
                let _ = field.update(cx, |field, cx| field.end_drag(cx));
            }
        });
    }
}

/// What the last frame showed.
#[derive(Default)]
pub struct Shown {
    pub rows: Rows,
    pub bounds: Bounds<Pixels>,
    /// How much of the text is before the visible part.
    pub scroll: gpui::Point<Pixels>,
    /// Pixels of the screen for one pixel of the app.
    pub scale: f32,
}

impl Shown {
    /// Where the text starts in the window.
    pub fn origin(&self) -> gpui::Point<Pixels> {
        self.bounds.origin - self.scroll
    }

    /// The position in the text that is nearest to a point of the window.
    pub fn position(&self, place: gpui::Point<Pixels>) -> usize {
        self.rows.position(place - self.origin())
    }

    /// The largest scroll.
    pub fn end(&self) -> gpui::Point<Pixels> {
        let hidden = self.rows.size() - self.bounds.size;
        point(
            hidden.width.max(Pixels::ZERO),
            hidden.height.max(Pixels::ZERO),
        )
    }

    /// Scrolls as little as possible to show the cursor.
    pub fn reveal(&mut self, head: usize) {
        let place = self.rows.place(head);
        let room = self.bounds.size;
        self.scroll.x = self
            .scroll
            .x
            .min(place.x)
            .max(place.x + CURSOR - room.width);
        self.scroll.y = self
            .scroll
            .y
            .min(place.y)
            .max(place.y + self.rows.height() - room.height);
    }

    /// Keeps the scroll inside of the text.
    pub fn limit(&mut self) {
        let end = self.end();
        self.scroll.x = self.scroll.x.min(end.x).max(Pixels::ZERO);
        self.scroll.y = self.scroll.y.min(end.y).max(Pixels::ZERO);
    }
}
