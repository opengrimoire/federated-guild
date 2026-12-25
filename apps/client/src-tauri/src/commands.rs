//! Commands of the interface. Each one calls one function of `guild-app`.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use guild_app::{
    About, Answer, App, DraftCheck, Fault, FileView, GroupId, Invited, NewGroup, NumbersPage,
    NumbersWords, Overview, Preferences, ProposalId, Result, ResultPage, ResultWords, Setting,
    StudyDraft, StudyPage, Template,
};
use tauri::async_runtime::{JoinHandle, spawn};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::window::Guard;
use crate::{dialogs, window};

/// The task that sends each new overview to the interface.
#[derive(Default)]
pub struct Follower(Mutex<Option<JoinHandle<()>>>);

/// The file of a copy that the person chose. The interface only knows its name.
#[derive(Default)]
pub struct ChosenCopy(Mutex<Option<PathBuf>>);

#[tauri::command]
pub fn preferences(app: State<'_, App>) -> Preferences {
    app.preferences()
}

#[tauri::command]
pub fn save_setting(handle: AppHandle, app: State<'_, App>, setting: Setting) -> Result<()> {
    if let Setting::Theme(theme) = setting {
        // Only the title bar would keep the old theme.
        let _ = window::set_theme(&handle, theme);
    }
    app.save_setting(setting)
}

#[tauri::command]
pub fn about(app: State<'_, App>) -> About {
    app.about()
}

// Without a window there is nobody who can see an error, so the commands for the window have none.

#[tauri::command]
pub fn show_window(handle: AppHandle) {
    let _ = window::show(&handle);
}

#[tauri::command]
pub fn follow_closing(guard: State<'_, Guard>, channel: Channel<()>) {
    guard.follow(channel);
}

#[tauri::command]
pub fn minimize_window(handle: AppHandle) {
    let _ = window::minimize(&handle);
}

#[tauri::command]
pub fn close_window(handle: AppHandle) {
    let _ = window::close(&handle);
}

/// Sends the overview now and after each change. A page that loads again takes the place of the last one.
#[tauri::command]
pub async fn follow_overview(
    handle: AppHandle,
    app: State<'_, App>,
    follower: State<'_, Follower>,
    channel: Channel<Overview>,
) -> Result<()> {
    let mut overview = app.follow().await?;
    let task = spawn(async move {
        let mut last: Option<Overview> = None;
        loop {
            let current = overview.borrow_and_update().clone();
            // The first overview is what the person sees after a start, so it is no news.
            if last.is_some_and(|last| current.has_news_since(&last)) {
                let _ = window::call_attention(&handle);
            }
            last = Some(current.clone());
            if channel.send(current).is_err() || overview.changed().await.is_err() {
                return;
            }
        }
    });
    let last = follower
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(task);
    if let Some(last) = last {
        last.abort();
    }
    Ok(())
}

#[tauri::command]
pub async fn look(app: State<'_, App>) -> Result<()> {
    app.look().await;
    Ok(())
}

#[tauri::command]
pub async fn read_invitation(app: State<'_, App>, text: String) -> Result<Invited> {
    app.read_invitation(&text).await
}

#[tauri::command]
pub async fn join(app: State<'_, App>, text: String) -> Result<GroupId> {
    app.join(&text).await
}

#[tauri::command]
pub async fn create_group(app: State<'_, App>, group: NewGroup) -> Result<GroupId> {
    app.create_group(group).await
}

#[tauri::command]
pub async fn invite(app: State<'_, App>, group: GroupId, name: String) -> Result<String> {
    app.invite(&group, &name).await
}

#[tauri::command]
pub async fn invitation(app: State<'_, App>, group: GroupId, name: String) -> Result<String> {
    app.invitation(&group, &name).await
}

#[tauri::command]
pub async fn make_copy(
    handle: AppHandle,
    app: State<'_, App>,
    name: String,
) -> Result<Option<String>> {
    match dialogs::choose_place(&handle, &name).await? {
        Some(path) => app.make_copy(&path).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn choose_copy(
    handle: AppHandle,
    chosen: State<'_, ChosenCopy>,
) -> Result<Option<String>> {
    let Some(path) = dialogs::choose_file(&handle).await? else {
        return Ok(None);
    };
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name.into_owned();
    *chosen.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    Ok(Some(name))
}

#[tauri::command]
pub async fn restore(
    app: State<'_, App>,
    chosen: State<'_, ChosenCopy>,
    key: String,
) -> Result<()> {
    let path = chosen
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = path.ok_or(Fault::FileAccess)?;
    app.restore(&path, &key).await
}

#[tauri::command]
pub async fn start_draft(
    app: State<'_, App>,
    group: GroupId,
    template: Template,
) -> Result<StudyDraft> {
    app.start_draft(&group, template).await
}

#[tauri::command]
pub async fn check_draft(
    app: State<'_, App>,
    group: GroupId,
    draft: StudyDraft,
) -> Result<DraftCheck> {
    app.check_draft(&group, &draft).await
}

#[tauri::command]
pub async fn propose(app: State<'_, App>, group: GroupId, draft: StudyDraft) -> Result<ProposalId> {
    app.propose(&group, &draft).await
}

#[tauri::command]
pub async fn study(app: State<'_, App>, study: ProposalId) -> Result<StudyPage> {
    app.study(&study).await
}

#[tauri::command]
pub async fn decline(app: State<'_, App>, study: ProposalId) -> Result<()> {
    app.decline(&study).await
}

#[tauri::command]
pub async fn stop(app: State<'_, App>, study: ProposalId) -> Result<()> {
    app.stop(&study).await
}

#[tauri::command]
pub async fn start(app: State<'_, App>, study: ProposalId) -> Result<()> {
    app.start(&study).await
}

#[tauri::command]
pub async fn withdraw(app: State<'_, App>, study: ProposalId) -> Result<()> {
    app.withdraw(&study).await
}

#[tauri::command]
pub async fn sent_numbers(
    app: State<'_, App>,
    study: ProposalId,
    page: usize,
) -> Result<NumbersPage> {
    app.sent_numbers(&study, page).await
}

#[tauri::command]
pub async fn result(app: State<'_, App>, study: ProposalId, page: usize) -> Result<ResultPage> {
    app.result(&study, page).await
}

#[tauri::command]
pub async fn export_result(
    handle: AppHandle,
    app: State<'_, App>,
    study: ProposalId,
    name: String,
    words: ResultWords,
) -> Result<bool> {
    match dialogs::choose_place(&handle, &name).await? {
        Some(path) => app.export_result(&study, &path, words).await.map(|()| true),
        None => Ok(false),
    }
}

#[tauri::command]
pub async fn export_numbers(
    handle: AppHandle,
    app: State<'_, App>,
    study: ProposalId,
    name: String,
    words: NumbersWords,
) -> Result<bool> {
    match dialogs::choose_place(&handle, &name).await? {
        Some(path) => app
            .export_numbers(&study, &path, words)
            .await
            .map(|()| true),
        None => Ok(false),
    }
}

#[tauri::command]
pub async fn open_file(
    handle: AppHandle,
    app: State<'_, App>,
    study: ProposalId,
) -> Result<Option<FileView>> {
    match dialogs::choose_table(&handle).await? {
        Some(path) => app.open_file(&study, &path).await.map(Some),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn file(app: State<'_, App>, study: ProposalId) -> Result<Option<FileView>> {
    Ok(app.file(&study).await)
}

#[tauri::command]
pub async fn answer(
    app: State<'_, App>,
    study: ProposalId,
    revision: u32,
    answer: Answer,
) -> Result<FileView> {
    app.answer(&study, revision, answer).await
}

#[tauri::command]
pub async fn planned_numbers(
    app: State<'_, App>,
    study: ProposalId,
    revision: u32,
    page: usize,
) -> Result<NumbersPage> {
    app.planned_numbers(&study, revision, page).await
}

#[tauri::command]
pub async fn approve(app: State<'_, App>, study: ProposalId, revision: u32) -> Result<()> {
    app.approve(&study, revision).await
}
