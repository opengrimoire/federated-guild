//! Example states of the app, for images, for tests and for checks from outside. The app that ships does not have them.

mod controls;
mod example;
mod frame;
#[cfg(all(test, target_os = "linux"))]
mod images;
#[cfg(feature = "scenes")]
mod open;
#[cfg(test)]
mod walk;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io;
use std::mem;

use gpui::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window};
use guild_app::{Answer, Exposure, Fault, FileView, GroupId, Preferences, Template};
use guild_data::{Filter, Keep};

#[cfg(test)]
pub use example::sales;
pub use example::{
    APPROVED, DONE, Example, FAILED, INVITATION, MARKET, ORDERS, PICTURE, RUNNING, SALES, SHOP,
    STOPPED, WAITING,
};
#[cfg(not(test))]
use example::{COPY_KEY, Quiet, Start};
#[cfg(test)]
pub use example::{COPY_KEY, Quiet, Start};
#[cfg(feature = "scenes")]
pub use open::show;

use crate::app::route::View;
use crate::app::settings::Section;
use crate::app::settings::licenses::PACKAGES;
use crate::app::{Shell, choices};
use crate::file::{FilePage, Step};
use crate::propose::{self, ProposePage};
use crate::study::{Act, Row, Seen, StudyView};
use crate::work::{Chosen, Work};

/// An example state.
struct Scene {
    name: &'static str,
    /// What the core knows.
    start: fn() -> Start,
    open: fn(&mut Window, &mut App) -> AnyView,
}

/// The whole app, as it is after its start.
const fn app(name: &'static str, start: fn() -> Start) -> Scene {
    Scene {
        name,
        start,
        open: |window, cx| cx.new(|cx| Shell::new(window, cx)).into(),
    }
}

/// The whole app after something happened in it.
fn with_shell(
    window: &mut Window,
    cx: &mut App,
    then: fn(&mut Shell, &mut Window, &mut Context<Shell>),
) -> AnyView {
    let shell = cx.new(|cx| Shell::new(window, cx));
    shell.update(cx, |shell, cx| then(shell, window, cx));
    shell.into()
}

/// The settings with an open section.
fn with_settings(window: &mut Window, cx: &mut App, section: Section) -> AnyView {
    let shell = cx.new(|cx| Shell::new(window, cx));
    let settings = shell.read(cx).settings().clone();
    settings.update(cx, |settings, cx| settings.show(section, window, cx));
    shell.into()
}

/// A person pasted an invitation.
fn invited(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let form = shell.join_form(window, cx);
    form.update(cx, |form, cx| form.write(INVITATION, cx));
}

/// A person chose the file of a copy.
fn with_copy(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let copy = Chosen::example("Federated Guild 2026-03-02.guildcopy");
    let form = shell.restore_form(window, cx);
    form.update(cx, |form, cx| form.show(copy, cx));
}

/// The group that the person administers is open.
fn own_group(shell: &mut Shell, _: &mut Window, cx: &mut Context<Shell>) {
    shell.open(View::Groups, cx);
    let own = Example::groups()
        .into_iter()
        .find(|group| group.is_administrator);
    if let Some(group) = own {
        let page = shell.groups_page(cx);
        page.update(cx, |page, cx| page.open(group.id, cx));
    }
}

/// The administrator asked for the text of an invitation.
fn invitation(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    own_group(shell, window, cx);
    let invited = Example::groups()
        .into_iter()
        .find(|group| group.is_administrator);
    let Some(group) = invited else {
        return;
    };
    let page = shell.groups_page(cx);
    let invitations = page.update(cx, |page, cx| page.invitations(group.id, window, cx));
    for organization in group.invited.into_iter().take(1) {
        invitations.update(cx, |invitations, cx| {
            invitations.ask(organization, window, cx);
        });
    }
}

/// A person opened the invented file of a shop for the study that waits.
fn with_file(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented(SALES, shell, window, cx);
}

/// A person opened a file with more kinds of shops than the study has.
fn with_many_texts(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented(MARKET, shell, window, cx);
}

/// A person chose a file that is no table.
fn with_wrong_file(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented(PICTURE, shell, window, cx);
}

/// A study whose file has no open question, so that the person decides. Every row is closed.
fn with_ready_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(SHOP, StudyView::shown, shell, window, cx);
}

/// The same study with the dialog of its exact text.
fn with_exact_text(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(
        SHOP,
        |page, window, cx| {
            page.shown(window, cx);
            page.show_exact_text(cx);
        },
        shell,
        window,
        cx,
    );
}

/// The same study with the row of what is asked open.
fn with_open_row(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(
        SHOP,
        |page, window, cx| {
            page.shown(window, cx);
            page.show_row(Row::Asked, cx);
        },
        shell,
        window,
        cx,
    );
}

/// The same study with the whole text of one thing that the others can still find out.
fn with_open_line(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(
        SHOP,
        |page, window, cx| {
            page.shown(window, cx);
            page.show_line(Seen::Exposure(Exposure::FalseCount), cx);
        },
        shell,
        window,
        cx,
    );
}

/// The same study after the page of its file: the numbers of one part that would leave are in sight.
fn with_numbers(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(SHOP, StudyView::show_what_leaves, shell, window, cx);
}

/// A study whose file still has open questions.
fn with_open_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(SALES, StudyView::shown, shell, window, cx);
}

/// A study that the person declined while the others can still decide, so the decision can change.
fn with_declined_study(_: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let study = Example::undecided();
    let work = cx.global::<Work>();
    let declined = work.run(move |core| async move { core.decline(&study).await });
    cx.spawn_in(window, async move |shell, cx| {
        // A scene without the decision shows the study that waits, and a person sees it in the image.
        let _ = declined.await;
        let _ = shell.update_in(cx, |shell, _, cx| shell.open(View::Study(study), cx));
    })
    .detach();
}

/// The question before the person leaves a study.
fn with_question(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let study = Example::numbered(RUNNING);
    shell.open(View::Study(study), cx);
    shell
        .study_page(study, window, cx)
        .update(cx, |page, cx| page.ask_about(Act::Stop, window, cx));
}

/// The result of a study with its first table and every explanation.
fn with_result(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let study = Example::numbered(DONE);
    shell.open(View::Study(study), cx);
    let page = shell.study_page(study, window, cx);
    cx.observe(&page, |_, page, cx| {
        page.update(cx, |page, cx| page.show_result(cx));
    })
    .detach();
}

/// The page of the study that waits, with an invented file.
fn with_connected(
    name: &str,
    then: fn(&mut StudyView, &mut Window, &mut Context<StudyView>),
    shell: &mut Shell,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    let study = Example::undecided();
    shell.open(View::Study(study), cx);
    let page = shell.study_page(study, window, cx);
    let file = cx.global::<Work>().open_file(study, &Chosen::example(name));
    cx.spawn_in(window, async move |_, cx| {
        // A scene without its file shows the study without one, and a person sees it in the image.
        let _ = file.await;
        let _ = page.update_in(cx, then);
    })
    .detach();
}

/// A person chose an invented file for the study that waits.
fn with_invented(name: &str, shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let study = Example::undecided();
    shell.open(View::File(study), cx);
    let page = shell.file_page(study, window, cx);
    page.update(cx, |page, cx| {
        page.open(&Chosen::example(name), window, cx);
    });
}

/// The same, at a step that the person went to after the app read the file.
fn with_invented_at(
    name: &str,
    step: Step,
    then: fn(&mut FilePage, &mut Window, &mut Context<FilePage>),
    shell: &mut Shell,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    with_invented(name, shell, window, cx);
    let page = shell.file_page(Example::undecided(), window, cx);
    let is_there = Cell::new(false);
    cx.observe_in(&page, window, move |_, page, window, cx| {
        // The page chooses its step when the file comes, and the person goes to another one after that.
        if page.read(cx).file().is_none() || is_there.replace(true) {
            return;
        }
        page.update(cx, |page, cx| {
            page.go(step, cx);
            then(page, window, cx);
        });
    })
    .detach();
}

/// The step of the file, for a file that the app read without a question about it.
fn with_chosen_file(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented_at(SALES, Step::File, |_, _, _| (), shell, window, cx);
}

/// The same step with how the app reads the file in sight.
fn with_reading(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let show = |page: &mut FilePage, _: &mut Window, cx: &mut Context<FilePage>| {
        page.show_reading(cx);
    };
    with_invented_at(SALES, Step::File, show, shell, window, cx);
}

/// The rows of a file that has a question about them.
fn with_rows(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented_at(MARKET, Step::Rows, |_, _, _| (), shell, window, cx);
}

/// The column with the first question has the focus, so it stands out in the first lines of the file.
fn with_marked_column(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let seek = |page: &mut FilePage, _: &mut Window, cx: &mut Context<FilePage>| page.seek(cx);
    with_invented_at(MARKET, Step::Columns, seek, shell, window, cx);
}

/// The rows of a file that has totals, repeated rows and cancelled orders. The person did not answer yet.
fn with_doubtful_rows(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented(ORDERS, shell, window, cx);
}

/// The same rows after the answers about totals and repeated rows. The person now chooses which orders to use.
fn with_chosen_rows(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let answer = |page: &mut FilePage, window: &mut Window, cx: &mut Context<FilePage>| {
        let answers = [
            Answer::Totals {
                keep: Keep::LeaveOut,
            },
            Answer::EqualRows {
                keep: Keep::LeaveOut,
            },
        ];
        for answer in answers {
            page.answer(move |_| Some(answer), window, cx);
        }
        let by_state = |file: &FileView| {
            let state = file.columns.last()?;
            Some(Answer::Filters {
                filters: vec![Filter {
                    column: state.column.clone(),
                    texts: BTreeMap::new(),
                }],
            })
        };
        page.answer(by_state, window, cx);
    };
    with_invented_at(ORDERS, Step::Rows, answer, shell, window, cx);
}

/// A file that needs no answer, so the page opens at its rows with the button to go on.
fn with_complete_file(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_invented(SHOP, shell, window, cx);
}

/// The group that the person administers.
fn administered() -> Option<GroupId> {
    let mut groups = Example::groups().into_iter();
    let group = groups.find(|group| group.is_administrator)?;
    Some(group.id)
}

/// The administrator writes a study from a template.
fn with_study(
    template: Template,
    shell: &mut Shell,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Option<Entity<ProposePage>> {
    let group = administered()?;
    let template = Some(template);
    shell.open(View::Propose { group, template }, cx);
    Some(shell.propose_page(group, template?, window, cx))
}

/// The administrator tried to go on from a step that has empty fields.
fn with_empty_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let Some(page) = with_study(Template::Own, shell, window, cx) else {
        return;
    };
    let mut is_tried = false;
    let tried = cx.observe_in(&page, window, move |_, page, window, cx| {
        page.update(cx, |page, cx| {
            if page.fields().is_some() && !mem::replace(&mut is_tried, true) {
                page.go(propose::Step::Parts, window, cx);
            }
        });
    });
    tried.detach();
}

/// The options that the administrator writes, one in each line.
const OPTIONS: &str = "Restaurantes\nHoteles\nArtesanías";

/// The administrator is at a later step of a study, with the options that no template has.
fn with_study_at(
    step: propose::Step,
    shell: &mut Shell,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    let Some(page) = with_study(Template::Income, shell, window, cx) else {
        return;
    };
    let mut is_written = false;
    let written = cx.observe_in(&page, window, move |_, page, window, cx| {
        page.update(cx, |page, cx| {
            let options = page.fields().and_then(|fields| fields.segments.first());
            let Some(options) = options.map(|segment| segment.lines.field.clone()) else {
                return;
            };
            if !mem::replace(&mut is_written, true) {
                options.update(cx, |field, cx| field.set_text(OPTIONS, cx));
                page.changed(cx);
                page.go(step, window, cx);
            }
        });
    });
    written.detach();
}

/// The whole app with a view on the page.
macro_rules! at {
    ($name:literal, $start:expr, $view:expr) => {
        Scene {
            name: $name,
            start: || $start,
            open: |window, cx| {
                let shell = cx.new(|cx| Shell::new(window, cx));
                shell.update(cx, |shell, cx| shell.open($view, cx));
                shell.into()
            },
        }
    };
}

/// All scenes. The name is the one of the image.
const SCENES: &[Scene] = &[
    Scene {
        name: "controls",
        start: || Start::Empty,
        open: |window, cx| cx.new(|cx| controls::Controls::new(window, cx)).into(),
    },
    Scene {
        name: "frame",
        start: || Start::Empty,
        open: |window, cx| {
            cx.new(|cx| frame::Frame::new(frame::Kind::Decision, window, cx))
                .into()
        },
    },
    Scene {
        name: "frame-steps",
        start: || Start::Empty,
        open: |window, cx| {
            cx.new(|cx| frame::Frame::new(frame::Kind::Steps, window, cx))
                .into()
        },
    },
    app("studies", || Start::Usual),
    app("studies-empty", || Start::Empty),
    app("studies-none", || Start::Quiet(Quiet::Member)),
    app("studies-waits", || Start::Quiet(Quiet::Waiting)),
    app("studies-few", || Start::Quiet(Quiet::Few)),
    app("studies-first", || Start::Quiet(Quiet::Ready)),
    app("studies-offline", || Start::Offline),
    app("studies-loading", || Start::Loading),
    app("studies-lost", || Start::Fault(Fault::KeyMissing)),
    app("studies-locked", || Start::FaultOnce(Fault::Keyring)),
    app("studies-damaged", || Start::Fault(Fault::DamagedData)),
    app("studies-newer", || Start::Fault(Fault::OtherVersion)),
    app("studies-open-twice", || Start::Fault(Fault::AlreadyOpen)),
    Scene {
        name: "start-join",
        start: || Start::Empty,
        open: |window, cx| with_shell(window, cx, invited),
    },
    Scene {
        name: "join",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                shell.open(View::Join, cx);
                invited(shell, window, cx);
            })
        },
    },
    at!("create", Start::Usual, View::Create),
    at!("start-restore", Start::Empty, View::Restore),
    Scene {
        name: "restore",
        start: || Start::Fault(Fault::DamagedData),
        open: |window, cx| with_shell(window, cx, with_copy),
    },
    at!("groups", Start::Usual, View::Groups),
    Scene {
        name: "groups-open",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, own_group),
    },
    Scene {
        name: "invitation",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, invitation),
    },
    Scene {
        name: "copy-key",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                shell.open(View::Groups, cx);
                let copies = shell.copies().clone();
                copies.update(cx, |copies, cx| copies.show(COPY_KEY, window, cx));
            })
        },
    },
    Scene {
        name: "propose",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, _, cx| {
                if let Some(group) = administered() {
                    let template = None;
                    shell.open(View::Propose { group, template }, cx);
                }
            })
        },
    },
    Scene {
        name: "propose-form",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                with_study(Template::Income, shell, window, cx);
            })
        },
    },
    Scene {
        name: "propose-parts",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                with_study_at(propose::Step::Parts, shell, window, cx);
            })
        },
    },
    Scene {
        name: "propose-rules",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                with_study_at(propose::Step::Rules, shell, window, cx);
            })
        },
    },
    Scene {
        name: "propose-problems",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_empty_study),
    },
    at!("file", Start::Usual, View::File(Example::undecided())),
    Scene {
        name: "file-read",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_file),
    },
    Scene {
        name: "file-chosen",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_chosen_file),
    },
    Scene {
        name: "file-reading",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_reading),
    },
    Scene {
        name: "file-rows",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_rows),
    },
    Scene {
        name: "file-marked",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_marked_column),
    },
    Scene {
        name: "file-doubts",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_doubtful_rows),
    },
    Scene {
        name: "file-choices",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_chosen_rows),
    },
    Scene {
        name: "file-ready",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_complete_file),
    },
    Scene {
        name: "file-texts",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_many_texts),
    },
    Scene {
        name: "file-fault",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_wrong_file),
    },
    at!("study", Start::Usual, View::Study(Example::undecided())),
    Scene {
        name: "study-open",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_open_study),
    },
    Scene {
        name: "study-declined",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_declined_study),
    },
    Scene {
        name: "study-ready",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_ready_study),
    },
    Scene {
        name: "study-asked",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_open_row),
    },
    Scene {
        name: "study-exposure",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_open_line),
    },
    Scene {
        name: "study-exact",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_exact_text),
    },
    Scene {
        name: "study-leaves",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_numbers),
    },
    at!(
        "study-running",
        Start::Usual,
        View::Study(Example::numbered(RUNNING))
    ),
    at!(
        "study-approved",
        Start::Usual,
        View::Study(Example::numbered(APPROVED))
    ),
    at!(
        "study-waiting",
        Start::Usual,
        View::Study(Example::numbered(WAITING))
    ),
    at!(
        "study-done",
        Start::Usual,
        View::Study(Example::numbered(DONE))
    ),
    Scene {
        name: "study-done-table",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_result),
    },
    at!(
        "study-stopped",
        Start::Usual,
        View::Study(Example::numbered(STOPPED))
    ),
    at!(
        "study-failed",
        Start::Usual,
        View::Study(Example::numbered(FAILED))
    ),
    Scene {
        name: "study-stop",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, with_question),
    },
    at!("history", Start::Usual, View::History),
    at!("history-empty", Start::Quiet(Quiet::Ready), View::History),
    at!(
        "record",
        Start::Usual,
        View::Record(Example::numbered(DONE))
    ),
    at!(
        "record-counts",
        Start::Usual,
        View::Record(Example::numbered(RUNNING))
    ),
    Scene {
        name: "closing",
        start: || Start::Usual,
        open: |window, cx| with_shell(window, cx, Shell::ask),
    },
    Scene {
        name: "settings",
        start: || Start::Usual,
        open: |window, cx| with_settings(window, cx, Section::General),
    },
    Scene {
        name: "settings-data",
        start: || Start::Usual,
        open: |window, cx| with_settings(window, cx, Section::Data),
    },
    Scene {
        name: "licenses",
        start: || Start::Usual,
        open: |window, cx| {
            with_shell(window, cx, |shell, window, cx| {
                shell.settings().clone().update(cx, |settings, cx| {
                    settings.show(Section::About, window, cx);
                    let with_text = PACKAGES.iter().position(|part| part.texts().count() > 0);
                    settings.show_part(with_text.unwrap_or_default(), cx);
                });
            })
        },
    },
];

impl Scene {
    /// Prepares the program for this scene, before it has a window.
    fn prepare(&self, preferences: Preferences, cx: &mut App) -> io::Result<()> {
        cx.set_global(Work::example(Example::new((self.start)(), preferences))?);
        if let Err(error) = crate::assets::load_fonts(cx) {
            eprintln!("The font was not loaded: {error}");
        }
        choices::start(cx);
        crate::app::keys::bind(cx);
        crate::parts::bind(cx);
        Ok(())
    }
}

/// The content of the window of a scene.
struct Stage(AnyView);

impl Stage {
    fn new(scene: &Scene, window: &mut Window, cx: &mut App) -> Self {
        Self((scene.open)(window, cx))
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The page of the controls does not do it.
        choices::set_sizes(window, cx);
        self.0.clone()
    }
}
