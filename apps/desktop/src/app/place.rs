//! Where the window opens. It keeps its place between starts, and it never opens outside the screen.

use gpui::{
    App, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions,
    point, px, size,
};
use guild_app::WindowPlace;

use crate::{APP_ID, APP_NAME};

/// Size of the first window, before the scale of the text in the system.
const USUAL: (f32, f32) = (1280.0, 800.0);
/// Smallest size of the window. A smaller screen makes it smaller.
const SMALLEST: (f32, f32) = (800.0, 560.0);

/// The screens of the computer, without the parts that the system needs.
enum Screens {
    /// Their places. The first one is the main one.
    Known(Vec<Bounds<Pixels>>),
    /// The system places the window and does not say where it is, as Wayland does. This is the largest size.
    Sizes(Size<Pixels>),
}

/// How the window opens.
#[derive(Debug, PartialEq)]
struct Opening {
    /// Position of its screen in the list.
    screen: Option<usize>,
    bounds: Bounds<Pixels>,
    smallest: Size<Pixels>,
}

impl Opening {
    fn new(saved: Option<WindowPlace>, usual: Size<Pixels>, screens: &Screens) -> Self {
        let smallest = size(px(SMALLEST.0), px(SMALLEST.1));
        let saved = saved.map(bounds_of);
        let wanted = saved.map_or(usual, |saved| saved.size);
        let fitting = |screen: Size<Pixels>| {
            let smallest = smallest.min(&screen);
            (wanted.max(&smallest).min(&screen), smallest)
        };
        let screens = match screens {
            Screens::Known(screens) => screens,
            Screens::Sizes(largest) => {
                let (size, smallest) = fitting(*largest);
                return Self {
                    screen: None,
                    bounds: Bounds::new(point(px(0.0), px(0.0)), size),
                    smallest,
                };
            }
        };
        let before = saved.and_then(|saved| {
            let covered = |screen: &Bounds<Pixels>| {
                let both = saved.intersect(screen).size;
                f32::from(both.width).max(0.0) * f32::from(both.height).max(0.0)
            };
            let most = screens
                .iter()
                .enumerate()
                .max_by(|(_, one), (_, other)| covered(one).total_cmp(&covered(other)))?;
            (covered(most.1) > 0.0).then_some((most.0, saved.origin))
        });
        let index = before.map_or(0, |(index, _)| index);
        let screen = screens[index];
        let (size, smallest) = fitting(screen.size);
        let bounds = match before {
            Some((_, origin)) => {
                let last = screen.bottom_right() - point(size.width, size.height);
                Bounds::new(origin.min(&last).max(&screen.origin), size)
            }
            None => Bounds::centered_at(screen.center(), size),
        };
        Self {
            screen: Some(index),
            bounds,
            smallest,
        }
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "no screen has so many pixels that a number loses one"
)]
fn bounds_of(place: WindowPlace) -> Bounds<Pixels> {
    Bounds::new(
        point(px(place.x as f32), px(place.y as f32)),
        size(px(place.width as f32), px(place.height as f32)),
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a number outside the range becomes the nearest one"
)]
fn place_of(bounds: Bounds<Pixels>, is_maximized: bool) -> WindowPlace {
    let round = |length: Pixels| f32::from(length).round();
    WindowPlace {
        x: round(bounds.origin.x) as i32,
        y: round(bounds.origin.y) as i32,
        width: round(bounds.size.width) as u32,
        height: round(bounds.size.height) as u32,
        is_maximized,
    }
}

/// The place to keep. A window that fills the screen keeps its place from before, because X11 only says how large it is now.
pub fn now(bounds: WindowBounds, before: Option<WindowPlace>) -> WindowPlace {
    match bounds {
        WindowBounds::Windowed(bounds) => place_of(bounds, false),
        WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => before.map_or_else(
            || place_of(bounds, true),
            |before| WindowPlace {
                is_maximized: true,
                ..before
            },
        ),
    }
}

/// The options of the window, at the place where it was the last time.
pub fn options(saved: Option<WindowPlace>, cx: &App) -> WindowOptions {
    let mut displays = cx.displays();
    let screens = if let Some(main) = cx.primary_display().filter(|_| !displays.is_empty()) {
        displays.sort_by_key(|display| display.id() != main.id());
        Screens::Known(
            displays
                .iter()
                .map(|display| display.visible_bounds())
                .collect(),
        )
    } else {
        let largest = displays
            .iter()
            .map(|display| display.visible_bounds().size)
            .reduce(|one, other| one.max(&other));
        Screens::Sizes(largest.unwrap_or(size(px(USUAL.0), px(USUAL.1))))
    };
    let scale = cx.text_scale_factor();
    let usual = size(px(USUAL.0 * scale), px(USUAL.1 * scale));
    let opening = Opening::new(saved, usual, &screens);
    let bounds = if saved.is_some_and(|saved| saved.is_maximized) {
        WindowBounds::Maximized(opening.bounds)
    } else {
        WindowBounds::Windowed(opening.bounds)
    };
    WindowOptions {
        window_bounds: Some(bounds),
        // Windows ignores a place that is not on this screen.
        display_id: opening.screen.map(|screen| displays[screen].id()),
        window_min_size: Some(opening.smallest),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(APP_ID.to_owned()),
        ..WindowOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: (f32, f32, f32, f32) = (0.0, 0.0, 1920.0, 1040.0);
    /// At the left of the laptop.
    const LEFT: (f32, f32, f32, f32) = (-2560.0, -200.0, 2560.0, 1400.0);
    const SMALL: (f32, f32, f32, f32) = (0.0, 0.0, 1024.0, 728.0);

    fn at((x, y, width, height): (f32, f32, f32, f32)) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn open(
        saved: Option<(f32, f32, f32, f32)>,
        screens: &[(f32, f32, f32, f32)],
    ) -> (Option<usize>, Bounds<Pixels>) {
        let screens = Screens::Known(screens.iter().copied().map(at).collect());
        let saved = saved.map(|saved| place_of(at(saved), false));
        let opening = Opening::new(saved, size(px(USUAL.0), px(USUAL.1)), &screens);
        (opening.screen, opening.bounds)
    }

    #[test]
    fn the_first_window_is_in_the_middle_of_the_main_screen() {
        let middle = at((320.0, 120.0, 1280.0, 800.0));
        assert_eq!(open(None, &[LAPTOP, LEFT]), (Some(0), middle));
    }

    #[test]
    fn a_window_opens_where_it_was() {
        for place in [
            (100.0, 50.0, 1000.0, 700.0),
            (-2000.0, -100.0, 1500.0, 900.0),
        ] {
            let (_, bounds) = open(Some(place), &[LAPTOP, LEFT]);
            assert_eq!(bounds, at(place));
        }
        let left = open(Some((-2000.0, -100.0, 1500.0, 900.0)), &[LAPTOP, LEFT]);
        assert_eq!(left.0, Some(1));
    }

    #[test]
    fn a_window_of_a_screen_that_is_gone_goes_to_the_main_one() {
        let gone = Some((-2000.0, -100.0, 1000.0, 700.0));
        let middle = at((460.0, 170.0, 1000.0, 700.0));
        assert_eq!(open(gone, &[LAPTOP]), (Some(0), middle));
    }

    #[test]
    fn a_window_is_never_larger_than_the_screen_or_partly_outside() {
        let whole = at(SMALL);
        assert_eq!(open(None, &[SMALL]).1, whole);
        assert_eq!(open(Some((10.0, -30.0, 1900.0, 1000.0)), &[SMALL]).1, whole);
        let (_, corner) = open(Some((1800.0, 900.0, 1000.0, 700.0)), &[LAPTOP]);
        assert_eq!(corner, at((920.0, 340.0, 1000.0, 700.0)));
        let (_, above) = open(Some((-50.0, -300.0, 1000.0, 700.0)), &[LAPTOP]);
        assert_eq!(above, at((0.0, 0.0, 1000.0, 700.0)));
    }

    #[test]
    fn a_window_is_never_too_small_but_a_small_screen_shows_all_of_it() {
        let (_, bounds) = open(Some((5.0, 5.0, 0.0, 0.0)), &[LAPTOP]);
        // Nothing of it was on a screen.
        assert_eq!(bounds.size, size(px(800.0), px(560.0)));
        let tiny = Screens::Known(vec![at((0.0, 0.0, 640.0, 480.0))]);
        let opening = Opening::new(None, size(px(1280.0), px(800.0)), &tiny);
        assert_eq!(opening.smallest, size(px(640.0), px(480.0)));
        assert_eq!(opening.bounds, at((0.0, 0.0, 640.0, 480.0)));
    }

    #[test]
    fn a_system_without_places_keeps_only_the_size() {
        let saved = Some(place_of(at((0.0, 0.0, 1500.0, 900.0)), true));
        let screens = Screens::Sizes(size(px(1366.0), px(1000.0)));
        let opening = Opening::new(saved, size(px(1280.0), px(800.0)), &screens);
        assert_eq!(opening.screen, None);
        assert_eq!(opening.bounds.size, size(px(1366.0), px(900.0)));
    }

    #[test]
    fn a_window_that_fills_the_screen_goes_back_to_its_place() {
        let before = place_of(at((100.0, 50.0, 1000.0, 700.0)), false);
        let whole = at((0.0, 0.0, 1920.0, 1080.0));
        let kept = now(WindowBounds::Maximized(whole), Some(before));
        assert_eq!(
            kept,
            WindowPlace {
                is_maximized: true,
                ..before
            }
        );
        let back = now(WindowBounds::Windowed(bounds_of(before)), Some(kept));
        assert_eq!(back, before);
    }
}
