//! The bridge with the real core and, where it says so, a real server.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gpui::{
    Entity, IntoElement, Modifiers, Render, TestAppContext, Window, div, point, prelude::*, px,
};
use guild_app::{Fault, NewGroup, Overview};
use guild_lab::town::{CODE, Town};
use tokio::sync::oneshot;

use super::{Desk, Loaded, Work};
use crate::testing::{Folder, until};

fn desk(work: Work, cx: &mut TestAppContext) -> Entity<Desk> {
    // The answers come from the threads of the runtime.
    cx.executor().allow_parking();
    cx.update(|cx| {
        cx.set_global(work);
        cx.new(Desk::new)
    })
}

fn overview(desk: &Entity<Desk>, cx: &TestAppContext) -> Loaded<Overview> {
    desk.read_with(cx, |desk, _| desk.overview().clone())
}

/// A screen that waits for a slow answer and has a control.
struct Screen {
    clicks: usize,
    answer: Loaded<u32>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("control")
            .size_full()
            .on_click(cx.listener(|screen, _, _, cx| {
                screen.clicks += 1;
                cx.notify();
            }))
    }
}

#[gpui::test]
fn the_window_stays_free_while_the_core_is_slow(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let engine = folder.engine();
    let work = engine.work();
    cx.executor().allow_parking();
    let (finish, finished) = oneshot::channel();
    let (screen, window) = cx.add_window_view(|_, cx| {
        let answer = work.run(|_| async move { finished.await.map_err(|_| Fault::Folder) });
        cx.spawn(async move |screen, cx| {
            let answer = answer.await;
            screen
                .update(cx, |screen: &mut Screen, cx| {
                    screen.answer = answer.into();
                    cx.notify();
                })
                .unwrap();
        })
        .detach();
        Screen {
            clicks: 0,
            answer: Loaded::Waiting,
        }
    });
    for clicks in 1..=3 {
        window.simulate_click(point(px(20.0), px(20.0)), Modifiers::none());
        let (counted, answer) = screen.read_with(window, |screen, _| {
            (screen.clicks, screen.answer.ready().copied())
        });
        assert_eq!((counted, answer), (clicks, None));
    }
    finish.send(7).unwrap();
    until(window, |cx| {
        screen.read_with(cx, |screen, _| screen.answer == Loaded::Ready(7))
    });
    engine.close();
}

#[test]
fn a_screen_that_closes_does_not_stop_its_action() {
    let folder = Folder::new();
    let engine = folder.engine();
    let done = Arc::new(AtomicBool::new(false));
    let action = Arc::clone(&done);
    drop(engine.work().run(|_| async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        action.store(true, Ordering::SeqCst);
        Ok(())
    }));
    assert!(!done.load(Ordering::SeqCst));
    // The end of the program waits for it.
    engine.close();
    assert!(done.load(Ordering::SeqCst));
}

#[gpui::test]
fn the_desk_shows_every_change(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let engine = folder.engine();
    let work = engine.work();
    let town = engine
        .runtime
        .block_on(Town::start(&folder.join("")))
        .unwrap();
    let desk = desk(work.clone(), cx);
    assert_eq!(overview(&desk, cx), Loaded::Waiting);
    until(cx, |cx| {
        overview(&desk, cx) == Loaded::Ready(Overview::default())
    });
    let group = NewGroup {
        server: town.address.clone(),
        name: "Shops of the old town".to_owned(),
        organization: Some("Shop 0".to_owned()),
        code: Some(CODE.to_owned()),
    };
    drop(work.run(|core| async move { core.create_group(group).await }));
    until(cx, |cx| {
        let overview = overview(&desk, cx);
        overview.ready().is_some_and(|overview| {
            let names = overview.groups.iter().map(|group| group.name.as_str());
            names.eq(["Shops of the old town"])
        })
    });
    engine.close();
}

#[gpui::test]
fn a_person_can_try_again_after_a_fault(cx: &mut TestAppContext) {
    let folder = Folder::new();
    let other = folder.engine();
    let opened = other.work().run(|core| async move { core.follow().await });
    other.runtime.block_on(opened).unwrap();
    let engine = folder.engine();
    let desk = desk(engine.work(), cx);
    until(cx, |cx| {
        overview(&desk, cx) == Loaded::Fault(Fault::AlreadyOpen)
    });
    // The end of a program gives its data free.
    other.close();
    desk.update(cx, Desk::try_again);
    // The person can still read what went wrong.
    assert_eq!(overview(&desk, cx), Loaded::Fault(Fault::AlreadyOpen));
    assert!(desk.read_with(cx, |desk, _| desk.is_opening()));
    until(cx, |cx| overview(&desk, cx).ready().is_some());
    engine.close();
}

#[test]
fn a_fault_of_the_app_does_not_end_the_window() {
    let folder = Folder::new();
    let engine = folder.engine();
    let (start, started) = oneshot::channel::<()>();
    let answer = engine.work().run(|_| async move {
        started.await.expect("nobody started the action");
        Ok(())
    });
    drop(start);
    assert_eq!(engine.runtime.block_on(answer), Err(Fault::Broken));
    // The lock of a broken action is free, so the end does not wait for it.
    engine.close();
}
