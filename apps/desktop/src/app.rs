//! The window and what is always in it.

mod bar;
pub mod choices;
mod closing;
mod forms;
pub mod keys;
mod news;
mod page;
pub mod place;
pub mod route;
pub mod settings;
mod start;
mod tabs;

use std::time::Duration;

use gpui::{
    App, Context, Div, Entity, ExternalPaths, FocusHandle, IntoElement, MouseButton,
    NavigationDirection, Render, Role, Subscription, Task, Window, div, prelude::*,
};
use guild_app::{
    GroupId, News, Overview, Percent, ProposalId, Setting, Template, Theme, WindowPlace,
};

use crate::APP_NAME;
use crate::app::forms::Forms;
use crate::app::news::{Unseen, answer_notifications};
use crate::app::page::{asks, page, step};
use crate::app::route::{Area, Route, View};
use crate::app::settings::{Section, Settings, settings_dialog};
use crate::assets::FONT;
use crate::copies::{Copies, key_dialog};
use crate::groups::start as start_page;
use crate::parts::drop::{Held, takes_files};
use crate::parts::focus::{Borrowed, focus_next, focus_previous};
use crate::parts::frame::frame;
use crate::parts::scroll::{Scroll, keys_scroll, smooth_wheel, stop_scrolling};
use crate::parts::style::TextStyles;
use crate::propose::templates;
use crate::texts::{file as file_texts, groups as group_texts, language, propose as propose_texts};
use crate::theme::{ZOOMS, is_dark, larger, nearest, smaller, theme};
use crate::work::{Desk, Loaded};

/// How long the window stays still before the app keeps its place.
const STILL: Duration = Duration::from_millis(500);

/// The content of the window.
pub struct Shell {
    desk: Entity<Desk>,
    route: Route,
    forms: Forms,
    copies: Entity<Copies>,
    settings: Entity<Settings>,
    /// The tab under the pointer.
    pointed: Option<Area>,
    focus: FocusHandle,
    /// Where the window is, or was before it filled the screen.
    place: WindowPlace,
    keeping: Option<Task<()>>,
    /// The question before the window closes, while it is open.
    closing: Option<Borrowed>,
    unseen: Unseen,
    /// The files that a person holds over the page of a file.
    dragged: Held,
    _changes: [Subscription; 8],
}

impl Shell {
    /// Opens the data and shows it when it is here.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        choices::follow_system(window);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let desk = cx.new(Desk::new);
        let copies = cx.new(|_| Copies::new(desk.clone()));
        let settings = cx.new(|_| Settings::new(desk.clone(), copies.clone()));
        let dragged = cx.new(|_| None);
        let changes = [
            cx.observe(&dragged, |_, _, cx| cx.notify()),
            cx.observe(&desk, |_, _, cx| cx.notify()),
            cx.observe(&copies, |_, _, cx| cx.notify()),
            cx.observe(&settings, |_, _, cx| cx.notify()),
            cx.subscribe_in(&desk, window, |shell, _, news: &News, window, cx| {
                shell.tell(news, window, cx);
            }),
            cx.observe_window_activation(window, |shell, window, cx| {
                if window.is_window_active() {
                    shell.see_news(cx);
                    shell.desk.update(cx, |desk, cx| desk.look(cx));
                }
            }),
            cx.observe_window_bounds(window, Self::keep_place_later),
            // The part with the focus can disappear, but the keys of the app still work.
            cx.on_focus_lost(window, |shell, window, cx| {
                let near = window.focus_lost_restore_target(cx);
                window.focus(near.as_ref().unwrap_or(&shell.focus), cx);
            }),
        ];
        let shell = cx.weak_entity();
        answer_notifications(window.window_handle(), shell.clone(), cx);
        window.on_window_should_close(cx, move |window, cx| {
            // Without a shell there is nothing to keep or to ask, and the window closes.
            shell
                .update(cx, |shell, cx| shell.may_close(window, cx))
                .unwrap_or(true)
        });
        let saved = choices::choices(cx).window;
        Self {
            desk,
            route: Route::new(View::Studies),
            forms: Forms::default(),
            copies,
            settings,
            pointed: None,
            focus,
            place: saved.unwrap_or_else(|| place::now(window.window_bounds(), None)),
            keeping: None,
            closing: None,
            unseen: Unseen::default(),
            dragged,
            _changes: changes,
        }
    }

    /// Waits until the window is still. While it moves, X11 can say a size before it says that the window fills the screen.
    fn keep_place_later(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keeping = Some(cx.spawn_in(window, async move |shell, cx| {
            cx.background_executor().timer(STILL).await;
            // The window can be closed already.
            let _ = shell.update_in(cx, |shell, window, cx| shell.keep_place(window, cx));
        }));
    }

    /// Saves the place of the window, if it is another one.
    fn keep_place(&mut self, window: &Window, cx: &mut App) {
        self.place = place::now(window.window_bounds(), Some(self.place));
        if choices::choices(cx).window != Some(self.place) {
            choices::choose(Setting::Window(self.place), window.appearance(), cx);
        }
    }

    /// Closes the window without a question.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_place(window, cx);
        window.remove_window();
    }
}

/// Changes the zoom to another level.
fn zoom(next: fn(Percent, &[Percent]) -> Percent, window: &Window, cx: &mut App) {
    let now = nearest(choices::choices(cx).zoom, ZOOMS);
    let zoom = Setting::Zoom(next(now, ZOOMS));
    choices::choose(zoom, window.appearance(), cx);
}

/// Changes to the theme that is not visible now.
fn toggle_theme(window: &Window, cx: &mut App) {
    let next = if is_dark(choices::choices(cx).theme, window.appearance()) {
        Theme::Light
    } else {
        Theme::Dark
    };
    choices::choose(Setting::Theme(next), window.appearance(), cx);
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        choices::set_sizes(window, cx);
        let undecided = self.desk.read(cx).undecided();
        let area = self.route.view().area();
        let tabs = tabs::tabs(area, self.pointed, undecided, window, cx);
        self.prepare_forms(window, cx);
        let page = self.page(cx);
        let inside = div()
            .id("app")
            .role(Role::Window)
            .aria_label(APP_NAME)
            .track_focus(&self.focus)
            .on_action(cx.listener(|shell, _: &keys::CloseApp, window, cx| {
                shell.try_to_close(window, cx);
            }))
            .on_action(|_: &keys::NextControl, window, cx| focus_next(window, cx))
            .on_action(|_: &keys::PreviousControl, window, cx| focus_previous(window, cx))
            .on_action(|_: &keys::ToggleTheme, window, cx| toggle_theme(window, cx))
            .on_action(cx.listener(|shell, _: &keys::OpenSettings, window, cx| {
                shell.show_settings(Section::General, window, cx);
            }))
            .on_action(|_: &keys::ZoomIn, window, cx| zoom(larger, window, cx))
            .on_action(|_: &keys::ZoomOut, window, cx| zoom(smaller, window, cx))
            .on_action(|_: &keys::ZoomReset, window, cx| {
                zoom(|_, _| Percent::default(), window, cx);
            })
            .on_action(cx.listener(|shell, go: &keys::GoToArea, window, cx| {
                if let Some(area) = Area::ALL.get(go.0) {
                    shell.go_to_area(*area, window, cx);
                }
            }))
            .on_action(cx.listener(|shell, _: &keys::NextArea, window, cx| {
                shell.go_to_area(shell.route.view().area().after(1), window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::PreviousArea, window, cx| {
                let last = Area::ALL.len() - 1;
                shell.go_to_area(shell.route.view().area().after(last), window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::Back, window, cx| {
                // The first page of an area has nothing to leave.
                if shell.route.view().is_step() {
                    shell.back(window, cx);
                }
            }))
            .on_action(cx.listener(|shell, _: &keys::GoBack, window, cx| shell.back(window, cx)))
            .on_action(cx.listener(|shell, _: &keys::GoForward, window, cx| {
                shell.forward(window, cx);
            }))
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|shell, _, window, cx| shell.back(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|shell, _, window, cx| shell.forward(window, cx)),
            );
        // The keys also scroll the page while the focus is on the title bar.
        let inside = keys_scroll(inside, self.route.scroll(), cx.entity_id())
            .size_full()
            .flex()
            .flex_col()
            .font_family(FONT)
            .body()
            .text_color(theme(cx).text)
            .child(smooth_wheel())
            .child(bar::bar(tabs, window, cx))
            .child(bar::page(page, window, cx));
        let settings = settings_dialog(&self.settings, window, cx);
        // The settings can make a copy, so its key is over them.
        let key = key_dialog(&self.copies, window, cx);
        let closing = self.closing_question(window, cx);
        let inside = inside.children(settings).children(key).children(closing);
        frame(inside, window, cx)
    }
}

/// The places of the person.
impl Shell {
    /// Opens a view.
    pub fn open(&mut self, view: View, cx: &mut Context<Self>) {
        if self.route.open(view) {
            moved(cx);
        }
    }

    /// Opens a section of the settings over the page.
    fn show_settings(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.show(section, window, cx));
    }

    /// Opens an area with a key. The next key then works in the page.
    fn go_to_area(&mut self, area: Area, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.open(area.first(), cx);
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.route.back() {
            window.focus(&self.focus, cx);
            moved(cx);
        }
    }

    fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.route.forward() {
            window.focus(&self.focus, cx);
            moved(cx);
        }
    }

    /// The page below the title bar.
    fn page(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let area = self.route.view().area();
        let content = div()
            .id("main")
            .role(Role::Main)
            .aria_label(area.name(language(cx)));
        let content = match self.desk.read(cx).overview() {
            Loaded::Ready(overview) => content
                .children(start::troubles(overview, cx))
                .child(self.view(overview, cx)),
            Loaded::Waiting | Loaded::Fault(_) => {
                content.child(div().min_h_full().flex().flex_col().justify_center().child(
                    start::without_data(&self.desk, self.forms.restore.as_ref(), cx),
                ))
            }
        };
        let scroll = Scroll::new("page", content)
            .track(self.route.scroll())
            .size_full();
        // A file can fall anywhere on the page of the connection.
        let file = self.forms.file.as_ref().map(|(_, page)| page.clone());
        let over = theme(cx).hover;
        let area = match file {
            Some(page) => {
                let take = move |files: &ExternalPaths, window: &mut Window, cx: &mut App| {
                    page.update(cx, |page, cx| page.dropped(files, window, cx));
                };
                takes_files(&self.dragged, over, take, cx)
            }
            None => div(),
        };
        area.size_full().child(scroll)
    }
}

impl Shell {
    /// The view that the person opened.
    fn view(&self, overview: &Overview, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let Forms {
            join,
            create,
            restore,
            ..
        } = &self.forms;
        if let Some((_, file)) = &self.forms.file {
            return step(file_texts::title(language), file.clone(), cx);
        }
        let question = |study: &ProposalId| {
            let known = overview.studies.iter().find(|known| known.id == *study);
            known.map(|known| known.title.clone()).unwrap_or_default()
        };
        if let (View::Study(_), Some((study, page, _))) = (self.route.view(), &self.forms.study) {
            return asks(question(study), page.clone(), cx);
        }
        if let (View::Record(_), Some((study, page, _))) = (self.route.view(), &self.forms.record) {
            return asks(question(study), page.clone(), cx);
        }
        if let View::Propose { group, template } = self.route.view() {
            return self.propose_view(group, template, cx);
        }
        match (self.route.view(), join, create, restore) {
            (View::Join, Some(form), ..) => {
                step(group_texts::join_title(language), form.clone(), cx)
            }
            (View::Create, _, Some(form), _) => {
                step(group_texts::create_title(language), form.clone(), cx)
            }
            (_, Some(join), _, Some(restore)) if self.is_at_start(cx) => {
                let create = cx.listener(|shell, _, _, cx| shell.open(View::Create, cx));
                page(start_page(join.clone(), restore.clone(), create, cx))
            }
            (View::Groups, ..) if self.forms.groups.is_some() => {
                page(div().children(self.forms.groups.clone()))
            }
            (View::Studies, ..) if self.forms.studies.is_some() => {
                let studies = self.forms.studies.as_ref();
                page(div().children(studies.map(|(studies, _)| studies.clone())))
            }
            (View::History, ..) => {
                let history = self.forms.history.as_ref();
                page(div().children(history.map(|(history, _)| history.clone())))
            }
            // The page of this view comes with the next frame.
            _ => page(div()),
        }
    }

    /// The templates of a study, or the study that the person writes from one.
    fn propose_view(&self, group: GroupId, template: Option<Template>, cx: &Context<Self>) -> Div {
        let language = language(cx);
        let Some(template) = template else {
            let shell = cx.weak_entity();
            let choose = move |template, _: &mut Window, cx: &mut App| {
                let view = View::Propose {
                    group,
                    template: Some(template),
                };
                // The window is there, because the person pressed something in it.
                let _ = shell.update(cx, |shell, cx| shell.open(view, cx));
            };
            return step(propose_texts::title(language), templates(choose, cx), cx);
        };
        let page = self.proposal(group, template, cx);
        let name = propose_texts::templates(language, template);
        step(name, div().children(page), cx)
    }
}

/// After another view is open.
fn moved(cx: &mut Context<Shell>) {
    // The wheel can still turn, but not on the new page.
    stop_scrolling(cx);
    cx.notify();
}

#[cfg(test)]
mod tests;
