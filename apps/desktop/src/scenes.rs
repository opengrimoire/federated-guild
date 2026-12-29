//! Example states of the app, for images, for tests and for checks from outside. The app that ships does not have them.

mod controls;
mod example;
#[cfg(all(test, target_os = "linux"))]
mod images;
#[cfg(test)]
mod walk;

use std::io;
use std::str::FromStr;

use gpui::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window};
use guild_app::{Fault, GroupId, Language, Percent, Preferences, Template, Theme};

#[cfg(test)]
pub use example::sales;
pub use example::{
    APPROVED, DONE, Example, FAILED, INVITATION, MARKET, PICTURE, RUNNING, SALES, SHOP, STOPPED,
    WAITING,
};
#[cfg(not(test))]
use example::{COPY_KEY, Start};
#[cfg(test)]
pub use example::{COPY_KEY, Start};

use crate::app::route::View;
use crate::app::settings::Section;
use crate::app::settings::licenses::PACKAGES;
use crate::app::{Shell, choices};
use crate::assets::Assets;
use crate::propose::ProposePage;
use crate::study::Act;
use crate::work::{Chosen, Work};

/// The option that asks for a scene in place of the app.
const OPTION: &str = "--scene";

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

/// The administrator asked for the text of an invitation.
fn invitation(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    shell.open(View::Groups, cx);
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

/// A study whose file has no open question, so that the person sees what would leave and decides. The exact text is open too.
fn with_ready_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(SHOP, shell, window, cx);
}

/// A study whose file still has open questions.
fn with_open_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    with_connected(SALES, shell, window, cx);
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
fn with_connected(name: &str, shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let study = Example::undecided();
    shell.open(View::Study(study), cx);
    let page = shell.study_page(study, window, cx);
    let file = cx.global::<Work>().open_file(study, &Chosen::example(name));
    cx.spawn_in(window, async move |_, cx| {
        // A scene without its file shows the study without one, and a person sees it in the image.
        let _ = file.await;
        let _ = page.update_in(cx, |page, window, cx| {
            page.shown(window, cx);
            page.show_exact_text(cx);
        });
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

/// The administrator tried to propose a study that has empty fields.
fn with_empty_study(shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>) {
    let Some(page) = with_study(Template::Own, shell, window, cx) else {
        return;
    };
    let tried = cx.observe_in(&page, window, |_, page, window, cx| {
        page.update(cx, |page, cx| {
            if page.fields().is_some() && !page.is_tried() {
                page.propose(window, cx);
            }
        });
    });
    tried.detach();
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
    app("studies", || Start::Usual),
    app("studies-empty", || Start::Empty),
    app("studies-none", || Start::Quiet),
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
    Scene {
        name: "restore",
        start: || Start::Fault(Fault::DamagedData),
        open: |window, cx| with_shell(window, cx, with_copy),
    },
    at!("groups", Start::Usual, View::Groups),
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
    at!("history-empty", Start::Quiet, View::History),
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
    fn named(name: &str) -> Option<&'static Self> {
        SCENES.iter().find(|scene| scene.name == name)
    }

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

/// Opens the scene that the command line asks for. Without one it answers `false`.
pub fn show() -> bool {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [option, name, options @ ..] = arguments.as_slice() else {
        return false;
    };
    if option != OPTION {
        return false;
    }
    let asked = Scene::named(name)
        .ok_or_else(|| {
            let names: Vec<&str> = SCENES.iter().map(|scene| scene.name).collect();
            format!("The scenes are: {}", names.join(", "))
        })
        .and_then(|scene| Ok((scene, preferences(options)?)));
    match asked {
        Ok((scene, preferences)) => gpui_platform::application()
            .with_assets(Assets)
            .run(move |cx| start(scene, preferences, cx)),
        Err(problem) => eprintln!("{problem}"),
    }
    true
}

/// How the scene looks, from the options after its name.
fn preferences(options: &[String]) -> Result<Preferences, String> {
    let mut preferences = Preferences {
        language: Some(Language::En),
        ..Preferences::default()
    };
    for option in options.chunks(2) {
        let [key, value] = option else {
            return Err(format!("{} has no value", option.concat()));
        };
        let unknown = || format!("{key} cannot be {value}");
        let percent = || u16::from_str(value).map(Percent).map_err(|_| unknown());
        match (key.as_str(), value.as_str()) {
            ("--theme", "light") => preferences.theme = Theme::Light,
            ("--theme", "dark") => preferences.theme = Theme::Dark,
            ("--language", "en") => preferences.language = Some(Language::En),
            ("--language", "es") => preferences.language = Some(Language::Es),
            ("--text", _) => preferences.text_size = percent()?,
            ("--zoom", _) => preferences.zoom = percent()?,
            _ => return Err(unknown()),
        }
    }
    Ok(preferences)
}

fn start(scene: &'static Scene, preferences: Preferences, cx: &mut App) {
    if let Err(error) = scene.prepare(preferences, cx) {
        eprintln!("The scene did not start: {error}");
        return cx.quit();
    }
    let options = crate::app::place::options(None, cx);
    let window = cx.open_window(options, move |window, cx| {
        let stage = Stage::new(scene, window, cx);
        cx.new(|_| stage)
    });
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!("The window did not open: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
