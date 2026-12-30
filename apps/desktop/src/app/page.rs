//! Which page the window shows for the view that is open, with its name and its way back.

use gpui::{
    AnyElement, App, Context, ExternalPaths, IntoElement, ParentElement, Role, Window, div,
    prelude::*,
};
use guild_app::{GroupId, Overview, ProposalId, Template};

use super::Shell;
use super::forms::Forms;
use super::route::View;
use super::start;
use crate::groups::start as start_page;
use crate::parts::drop::takes_files;
use crate::parts::page::{Page, above_with, scroll_with};
use crate::parts::scroll::Scroll;
use crate::propose::templates;
use crate::texts::{
    copies as copy_texts, groups as group_texts, language, propose as propose_texts,
};
use crate::theme::theme;
use crate::work::Loaded;

impl Shell {
    /// Gives the frame of each page what belongs to the window: the place of the view that is open, and the problems that go on while the app works.
    pub(super) fn around_pages(&self, cx: &mut Context<Self>) {
        scroll_with(self.route.scroll(), cx);
        let desk = self.desk.clone();
        let troubles = move |cx: &App| match desk.read(cx).overview() {
            Loaded::Ready(overview) => start::troubles(overview, cx),
            Loaded::Waiting | Loaded::Fault(_) => Vec::new(),
        };
        above_with(troubles, cx);
    }

    /// The page below the title bar.
    pub(super) fn page(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let area = self.route.view().area();
        let content = div()
            .id("main")
            .role(Role::Main)
            .aria_label(area.name(language(cx)))
            .size_full();
        let content = match self.desk.read(cx).overview() {
            Loaded::Ready(overview) => content.child(self.view(overview, cx)),
            Loaded::Waiting | Loaded::Fault(_) => {
                let alone = div().id("without-data").child(
                    div().min_h_full().flex().flex_col().justify_center().child(
                        start::without_data(&self.desk, self.forms.restore.as_ref(), cx),
                    ),
                );
                let scroll = Scroll::new("page", alone)
                    .track(self.route.scroll())
                    .size_full();
                content.child(scroll)
            }
        };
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
        area.size_full().child(content)
    }

    /// The view that the person opened, in its frame.
    fn view(&self, overview: &Overview, cx: &Context<Self>) -> AnyElement {
        let language = language(cx);
        let Forms {
            join,
            create,
            restore,
            ..
        } = &self.forms;
        let form = |form: AnyElement, name| Page::new(form).back().title(name).narrow();
        if let Some((_, file)) = &self.forms.file {
            // The page of a file has its own frame, because it has a bar with its steps.
            return file.clone().into_any_element();
        }
        let question = |study: &ProposalId| {
            let known = overview.studies.iter().find(|known| known.id == *study);
            known.map(|known| known.title.clone()).unwrap_or_default()
        };
        let asks = |study: &ProposalId, page: AnyElement| {
            let page = Page::new(page).back();
            page.question(question(study)).into_any_element()
        };
        // The page of a study has its own frame, because it puts the decision in the side panel.
        if let (View::Study(_), Some((_, page, _))) = (self.route.view(), &self.forms.study) {
            return page.clone().into_any_element();
        }
        // The list of the studies has its own frame, because the button of its head depends on the groups.
        if let (View::Studies, Some((studies, _))) = (self.route.view(), &self.forms.studies) {
            return studies.clone().into_any_element();
        }
        if let (View::Record(_), Some((study, page, _))) = (self.route.view(), &self.forms.record) {
            return asks(study, page.clone().into_any_element());
        }
        if let View::Propose { group, template } = self.route.view() {
            return self.propose_view(group, template, cx);
        }
        let page = match (self.route.view(), join, create, restore) {
            (View::Join, Some(join), ..) => form(
                join.clone().into_any_element(),
                group_texts::join_title(language),
            ),
            (View::Create, _, Some(create), _) => form(
                create.clone().into_any_element(),
                group_texts::create_title(language),
            ),
            (View::Restore, .., Some(restore)) => form(
                restore.clone().into_any_element(),
                copy_texts::go_on(language),
            ),
            (_, Some(join), ..) if self.is_at_start(cx) => {
                let shell = cx.weak_entity();
                let open = move |view, _: &mut Window, cx: &mut App| {
                    // The window is there, because the person pressed something in it.
                    let _ = shell.update(cx, |shell, cx| shell.open(view, cx));
                };
                Page::new(start_page(join.clone(), open, cx))
                    .title(group_texts::join_title(language))
                    .narrow()
            }
            (View::Groups, ..) if self.forms.groups.is_some() => {
                Page::new(div().children(self.forms.groups.clone()))
            }
            (View::History, ..) => {
                let history = self.forms.history.as_ref();
                Page::new(div().children(history.map(|(history, _)| history.clone())))
            }
            // The page of this view comes with the next frame.
            _ => Page::new(div()),
        };
        page.into_any_element()
    }

    /// The templates of a study, or the study that the person writes from one. That study has its own frame, because it puts what the study does in the side panel.
    fn propose_view(
        &self,
        group: GroupId,
        template: Option<Template>,
        cx: &Context<Self>,
    ) -> AnyElement {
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
            let page = Page::new(templates(choose, cx)).back();
            return page
                .title(propose_texts::title(language))
                .into_any_element();
        };
        match self.proposal(group, template, cx) {
            Some(page) => page.into_any_element(),
            // The page of this study comes with the next frame.
            None => Page::new(div())
                .back()
                .title(propose_texts::templates(language, template))
                .into_any_element(),
        }
    }
}
