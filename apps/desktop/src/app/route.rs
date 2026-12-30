//! Where the person is in the app, and the places before and after.

use std::mem;

use gpui::ScrollHandle;
use guild_app::{GroupId, ProposalId, Template};

use crate::assets::Icon;
use crate::texts::{Language, common};

/// A part of the app with its own tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Studies,
    Groups,
    History,
}

impl Area {
    /// All areas, in the order of the tabs.
    pub const ALL: [Self; 3] = [Self::Studies, Self::Groups, Self::History];

    /// The area that is this many tabs further. After the last tab comes the first one.
    pub fn after(self, tabs: usize) -> Self {
        let position = Self::ALL.iter().position(|&area| area == self);
        Self::ALL[(position.unwrap_or_default() + tabs) % Self::ALL.len()]
    }

    /// The first view of the area.
    pub fn first(self) -> View {
        match self {
            Self::Studies => View::Studies,
            Self::Groups => View::Groups,
            Self::History => View::History,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Studies => Icon::Studies,
            Self::Groups => Icon::Groups,
            Self::History => Icon::History,
        }
    }

    pub fn name(self, language: Language) -> &'static str {
        match self {
            Self::Studies => common::studies(language),
            Self::Groups => common::groups(language),
            Self::History => common::history(language),
        }
    }
}

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The studies of all groups.
    Studies,
    /// One study.
    Study(ProposalId),
    /// The connection of a file with a study.
    File(ProposalId),
    /// The groups of the organization.
    Groups,
    /// Joining another group.
    Join,
    /// Creating a group.
    Create,
    /// Going on from a copy, in an app without data.
    Restore,
    /// Proposing a study to a group. Without a template, the person chooses one first.
    Propose {
        group: GroupId,
        template: Option<Template>,
    },
    /// What the organization sent.
    History,
    /// One study of the history.
    Record(ProposalId),
}

impl View {
    pub fn area(self) -> Area {
        match self {
            Self::Studies | Self::Study(_) | Self::File(_) => Area::Studies,
            Self::Groups | Self::Join | Self::Create | Self::Restore | Self::Propose { .. } => {
                Area::Groups
            }
            Self::History | Self::Record(_) => Area::History,
        }
    }

    /// Whether it is inside its area, and not the first view of it.
    pub fn is_step(self) -> bool {
        self != self.area().first()
    }

    /// Whether both are the same step, with any content.
    fn is_same_step(self, other: Self) -> bool {
        self.is_step() && mem::discriminant(&self) == mem::discriminant(&other)
    }
}

/// A page asks the window to open another view.
pub struct Opens(pub View);

/// A view and how far down the person was in it.
#[derive(Clone, Debug)]
struct Place {
    view: View,
    scroll: ScrollHandle,
}

impl Place {
    fn new(view: View) -> Self {
        Self {
            view,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The view on the page, and the ones before and after it.
#[derive(Debug)]
pub struct Route {
    now: Place,
    past: Vec<Place>,
    future: Vec<Place>,
}

impl Route {
    pub fn new(view: View) -> Self {
        Self {
            now: Place::new(view),
            past: Vec::new(),
            future: Vec::new(),
        }
    }

    pub fn view(&self) -> View {
        self.now.view
    }

    /// How far down the page is.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.now.scroll
    }

    /// Opens a view. It answers whether the view changed.
    pub fn open(&mut self, view: View) -> bool {
        if view == self.now.view {
            return false;
        }
        self.past
            .push(mem::replace(&mut self.now, Place::new(view)));
        self.future.clear();
        true
    }

    /// Opens the view that follows a finished step. The step is over, so nothing leads back to it.
    pub fn finish(&mut self, view: View) {
        let step = self.now.view;
        self.past
            .retain(|place| place.view != view && !place.view.is_same_step(step));
        self.future.clear();
        self.now = Place::new(view);
    }

    /// Returns to the view before this one, or from a step to the first view of its area. It answers whether the view changed.
    pub fn back(&mut self) -> bool {
        let before = self.past.pop().or_else(|| {
            let view = self.now.view;
            view.is_step().then(|| Place::new(view.area().first()))
        });
        let Some(before) = before else {
            return false;
        };
        self.future.push(mem::replace(&mut self.now, before));
        true
    }

    /// Goes again to the view that the person came back from. It answers whether the view changed.
    pub fn forward(&mut self) -> bool {
        let Some(after) = self.future.pop() else {
            return false;
        };
        self.past.push(mem::replace(&mut self.now, after));
        true
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::*;

    const GROUP: GroupId = GroupId([1; 32]);

    fn propose(template: Option<Template>) -> View {
        View::Propose {
            group: GROUP,
            template,
        }
    }

    fn scroll_to(route: &Route, down: f32) {
        route.scroll().set_offset(point(px(0.0), px(-down)));
    }

    fn scrolled(route: &Route) -> f32 {
        -f32::from(route.scroll().offset().y)
    }

    #[test]
    fn back_and_forward_return_to_the_same_place_of_the_page() {
        let mut route = Route::new(View::Studies);
        scroll_to(&route, 300.0);
        assert!(route.open(View::Groups));
        scroll_to(&route, 10.0);
        assert!(!route.open(View::Groups));
        assert_eq!(scrolled(&route), 10.0);
        assert!(route.open(View::Join));
        assert_eq!(scrolled(&route), 0.0);
        assert!(route.back());
        assert_eq!((route.view(), scrolled(&route)), (View::Groups, 10.0));
        assert!(route.back());
        assert_eq!((route.view(), scrolled(&route)), (View::Studies, 300.0));
        assert!(!route.back());
        assert!(route.forward());
        assert_eq!((route.view(), scrolled(&route)), (View::Groups, 10.0));
        assert!(route.forward());
        assert_eq!(route.view(), View::Join);
        assert!(!route.forward());
    }

    #[test]
    fn another_way_ends_the_way_forward() {
        let mut route = Route::new(View::Studies);
        route.open(View::Groups);
        route.back();
        route.open(View::History);
        assert!(!route.forward());
        assert!(route.back());
        assert_eq!(route.view(), View::Studies);
    }

    #[test]
    fn nothing_leads_back_to_a_finished_step() {
        let mut route = Route::new(View::Studies);
        route.open(View::Groups);
        route.open(View::Create);
        route.finish(View::Groups);
        assert_eq!(route.view(), View::Groups);
        assert!(!route.forward());
        assert!(route.back());
        assert_eq!(route.view(), View::Studies);
        assert!(!route.back());
    }

    #[test]
    fn a_step_leads_back_to_its_area() {
        let mut route = Route::new(View::Studies);
        route.finish(View::Join);
        assert!(route.back());
        assert_eq!(route.view(), View::Groups);
        assert!(!route.back());
    }

    #[test]
    fn all_parts_of_a_finished_step_are_over() {
        let mut route = Route::new(View::Studies);
        route.open(View::Groups);
        route.open(propose(None));
        route.open(propose(Some(Template::Spend)));
        route.finish(View::Studies);
        assert!(route.back());
        assert_eq!(route.view(), View::Groups);
    }

    #[test]
    fn the_tabs_go_around() {
        assert_eq!(Area::Studies.after(1), Area::Groups);
        assert_eq!(Area::History.after(1), Area::Studies);
        assert_eq!(Area::Studies.after(Area::ALL.len() - 1), Area::History);
        for area in Area::ALL {
            assert_eq!(area.first().area(), area);
            assert!(!area.first().is_step());
        }
    }
}
