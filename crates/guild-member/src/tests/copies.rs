//! Copies, the record of what left, and what a restored installation can still do.

use std::collections::BTreeSet;

use guild_compute::preview;
use guild_protocol::{Attempt, Sum};

use super::*;
use crate::restore;

/// The files of a folder that belongs to a program.
fn files(folder: &Folder) -> crate::Folder {
    crate::Folder::open(&folder.0).unwrap()
}

/// Makes a copy of a shop, and returns the text of its key.
async fn copy(shop: &Shop, target: &std::path::Path) -> String {
    let key = shop.runtime.copy(&shop.folder.0, target).await.unwrap();
    key.to_text().to_string()
}

/// The shop loses its computer, and starts on a new one from a copy.
async fn move_to_copy(shop: &mut Shop, target: &std::path::Path, key: &str) {
    shop.runtime.close().await;
    shop.folder = Folder::new();
    shop.key = VaultKey::random(&mut system_random());
    let key = VaultKey::from_text(key).unwrap();
    restore(&files(&shop.folder), target, &key, &shop.key)
        .await
        .unwrap();
    shop.runtime = Shop::open(&shop.folder, &shop.key, &shop.faults, &shop.clock).await;
}

fn names(folder: &Folder) -> BTreeSet<String> {
    std::fs::read_dir(&folder.0)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect()
}

/// The question of the tests for the months after the first ones.
fn later_study() -> Study {
    let mut study = study();
    let months = i32::try_from(study.period_count()).unwrap();
    study.first_period = study.first_period.plus(months);
    study.last_period = study.last_period.plus(months);
    study
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_person_can_read_every_number_that_left_and_saw_it_before() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, false).await;
    let proposal = world.approved(study(), &everybody).await;
    let before = world.shops[0].runtime.disclosure(&proposal).await.unwrap();
    assert!(before.is_none());
    world.until(&everybody, &proposal, done).await;
    for (number, shop) in world.shops.iter().enumerate() {
        let sent = shop.runtime.disclosure(&proposal).await.unwrap().unwrap();
        assert_eq!(sent.study, study());
        assert_eq!(sent.sources, sources(SOURCE));
        let sums: Vec<_> = sent.sums.iter().map(|sum| (sum.sum, sum.attempt)).collect();
        assert_eq!(
            sums,
            [(Sum::Counts, Attempt::First), (Sum::Values, Attempt::First)]
        );
        assert!(sent.sums.iter().all(|sum| sum.moment == START));

        let table = Table::new(&study(), snapshot(number).rows).unwrap();
        let shown = preview(&study(), &table).unwrap();
        assert_eq!(shown.len(), sent.cells.len());
        for (shown, sent) in shown.iter().zip(&sent.cells) {
            assert_eq!(shown.has_data, sent.has_data);
            assert!(sent.values.is_none() || sent.values == shown.values);
        }
        assert!(sent.cells.iter().any(|cell| cell.values.is_some()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_look_at_an_invitation_changes_nothing() {
    let mut world = World::new(1, false).await;
    let invitation = world.shops[0]
        .runtime
        .invite(&world.group, "Shop of the corner")
        .await
        .unwrap();
    let guest = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    let invited = guest.runtime.look(&invitation).await.unwrap();
    assert_eq!(invited.group, world.group);
    assert_eq!(invited.name, "Shops of the market");
    assert_eq!(invited.organization, "Shop of the corner");
    assert_eq!(invited.membership, Membership::Outside);
    assert!(guest.runtime.groups().await.unwrap().is_empty());
    world.round().await;
    let groups = world.shops[0].runtime.groups().await.unwrap();
    assert_eq!(groups[0].members.len(), 1);
    assert_eq!(groups[0].invitations.len(), 1);

    guest.runtime.join(&invitation).await.unwrap();
    let invited = guest.runtime.look(&invitation).await.unwrap();
    assert_eq!(invited.membership, Membership::Waiting);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_study_starts_with_the_connection_that_shares_most_fields() {
    let world = World::new(1, false).await;
    let runtime = &world.shops[0].runtime;
    let fields = |names: &[&str]| -> BTreeSet<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    };
    let read = async |names: &[&str]| {
        let found = runtime.connection(&world.group, &fields(names)).await;
        found
            .unwrap()
            .map(|content| String::from_utf8(content.to_vec()).unwrap())
    };
    for (names, content) in [
        (&["income", "visits"][..], "two"),
        (&["income"], "one"),
        (&["rooms"], "other"),
    ] {
        runtime
            .keep_connection(&world.group, &fields(names), content.as_bytes())
            .await
            .unwrap();
    }
    assert_eq!(read(&["income", "visits"]).await.unwrap(), "two");
    // Both share one field, so the newest one wins.
    assert_eq!(read(&["income"]).await.unwrap(), "one");
    assert_eq!(read(&["nights"]).await, None);
    runtime
        .keep_connection(&world.group, &fields(&["income", "visits"]), b"new")
        .await
        .unwrap();
    assert_eq!(read(&["income"]).await.unwrap(), "new");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_shows_nothing_and_opens_only_with_its_key() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, false).await;
    let proposal = world.approved(study(), &everybody).await;
    world.until(&everybody, &proposal, done).await;
    let shop = &world.shops[1];
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    let key = copy(shop, &target).await;
    assert_eq!(names(&place), BTreeSet::from(["guild.copy".to_owned()]));
    let left = names(&shop.folder);
    assert!(
        left.iter().all(|name| !name.starts_with("copy-")),
        "{left:?}"
    );

    let bytes = std::fs::read(&target).unwrap();
    let secrets = [
        "Shops of the market",
        "Shop 1",
        SOURCE,
        "income",
        &world.address,
        "SQLite",
        &key,
    ];
    for secret in secrets {
        assert!(!contains(&bytes, secret.as_bytes()), "{secret}");
    }
    // The same search finds what a database shows, so it can find something.
    assert!(contains(&shop.disk(), b"SQLite"));
    assert!(contains(&shop.disk(), b"Shops of the market"));

    let folder = Folder::new();
    let local = VaultKey::random(&mut system_random());
    let other = VaultKey::random(&mut system_random());
    let good = VaultKey::from_text(&key).unwrap();
    assert!(
        restore(&files(&folder), &target, &other, &local)
            .await
            .is_err()
    );
    let mut damaged = bytes.clone();
    *damaged.last_mut().unwrap() ^= 1;
    let broken = place.0.join("broken.copy");
    for content in [&damaged[..], &bytes[..bytes.len() / 2], b"", b"a text"] {
        std::fs::write(&broken, content).unwrap();
        assert!(
            restore(&files(&folder), &broken, &good, &local)
                .await
                .is_err()
        );
    }
    let left = names(&folder);
    assert!(left.iter().all(|name| !name.contains(".db")), "{left:?}");

    // A copy never replaces the groups of a computer.
    let used = files(&world.shops[2].folder);
    let before = world.shops[2].runtime.groups().await.unwrap().len();
    assert!(matches!(
        restore(&used, &target, &good, &world.shops[2].key).await,
        Err(Error::NotNow)
    ));
    assert_eq!(world.shops[2].runtime.groups().await.unwrap().len(), before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_computer_has_its_history_and_goes_on() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, false).await;
    let first = world.approved(study(), &everybody).await;
    world.until(&everybody, &first, done).await;
    assert_eq!(
        world.shops[1].runtime.last_copy().await.unwrap(),
        crate::LastCopy {
            made: None,
            studies_after: 1
        }
    );
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    world.wait(1).await;
    let key = copy(&world.shops[1], &target).await;
    assert_eq!(
        world.shops[1].runtime.last_copy().await.unwrap(),
        crate::LastCopy {
            made: Some(START + 1),
            studies_after: 0
        }
    );
    let runtime = &world.shops[1].runtime;
    let identity = runtime.identity();
    let result = runtime.result(&first).await.unwrap().unwrap();
    let sent = runtime.disclosure(&first).await.unwrap().unwrap();

    move_to_copy(&mut world.shops[1], &target, &key).await;
    let runtime = &world.shops[1].runtime;
    assert_eq!(runtime.identity(), identity);
    let restored = runtime.result(&first).await.unwrap().unwrap();
    assert_eq!(restored.group, result.group);
    let restored = runtime.disclosure(&first).await.unwrap().unwrap();
    assert_eq!(restored.cells, sent.cells);
    assert_eq!(restored.sources, sent.sources);

    // The rule about earlier answers still works: another column for the same question.
    let second = world.propose(study()).await;
    world
        .until(&everybody, &second, |state| state.is_some())
        .await;
    let mut other = snapshot(1);
    other.sources = sources("another column");
    assert!(matches!(
        world.shops[1].runtime.approve(&second, &other).await,
        Err(Error::ChangedSources(Refusal::OtherNumbers))
    ));
    for number in everybody {
        world.shops[number]
            .runtime
            .approve(&second, &snapshot(number))
            .await
            .unwrap();
    }
    world.until(&everybody, &second, done).await;
}

/// A study ran between the copy and the restore. The restored computer does not know what it sent, so it must not answer about the same months again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_computer_does_not_answer_again_about_months_without_a_record() {
    let everybody = [0, 1, 2, 3, 4];
    let mut world = World::new(5, false).await;
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    let key = copy(&world.shops[1], &target).await;
    let first = world.approved(study(), &everybody).await;
    world.until(&everybody, &first, done).await;
    world.wait(1).await;

    move_to_copy(&mut world.shops[1], &target, &key).await;
    world
        .until(&[1], &first, |state| state == Some(StudyState::Elsewhere))
        .await;
    let shop = &world.shops[1];
    assert!(shop.runtime.result(&first).await.unwrap().is_none());
    assert!(shop.runtime.disclosure(&first).await.unwrap().is_none());

    let again = world.propose(study()).await;
    world
        .until(&everybody, &again, |state| state.is_some())
        .await;
    assert!(matches!(
        world.shops[1].runtime.approve(&again, &snapshot(1)).await,
        Err(Error::ChangedSources(Refusal::MissingRecord))
    ));

    // Other months are not a problem.
    let later = world.propose(later_study()).await;
    world
        .until(&everybody, &later, |state| state.is_some())
        .await;
    let months = i32::try_from(study().period_count()).unwrap();
    for number in everybody {
        let mut snapshot = snapshot(number);
        for row in &mut snapshot.rows {
            row.period = row.period.plus(months);
        }
        world.shops[number]
            .runtime
            .approve(&later, &snapshot)
            .await
            .unwrap();
    }
    world.until(&everybody, &later, done).await;
}

/// The copy has a study that waited for its start. The secrets of its sums are not in the copy, so the restored computer leaves it alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_study_of_the_old_computer_does_not_go_on_after_a_restore() {
    let mut world = World::new(6, false).await;
    let proposal = world.approved(study(), &[1]).await;
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    let key = copy(&world.shops[1], &target).await;
    move_to_copy(&mut world.shops[1], &target, &key).await;
    assert_eq!(
        world.shops[1].state(&proposal).await,
        Some(StudyState::Elsewhere)
    );
    assert!(
        world.shops[1]
            .runtime
            .approve(&proposal, &snapshot(1))
            .await
            .is_err()
    );
}

/// The old computer approved after the copy, and the study did not start. The server knows the approval, so the restored computer cannot give another one with other rows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_computer_finds_an_approval_that_it_does_not_know() {
    let mut world = World::new(6, false).await;
    let proposal = world.propose(study()).await;
    let everybody: Vec<usize> = (0..6).collect();
    world
        .until(&everybody, &proposal, |state| state.is_some())
        .await;
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    let key = copy(&world.shops[1], &target).await;
    let runtime = &world.shops[1].runtime;
    runtime.approve(&proposal, &snapshot(1)).await.unwrap();

    move_to_copy(&mut world.shops[1], &target, &key).await;
    assert_eq!(
        world.shops[1].state(&proposal).await,
        Some(StudyState::Proposed)
    );
    // Even when the person is faster than the first poll, the server refuses the second approval.
    let mut rows = snapshot(1);
    rows.rows[0].values[0] = Some(5);
    assert!(matches!(
        world.shops[1].runtime.approve(&proposal, &rows).await,
        Err(Error::Server(ServerError::Conflict))
    ));
    assert_eq!(
        world.shops[1].state(&proposal).await,
        Some(StudyState::Elsewhere)
    );

    move_to_copy(&mut world.shops[1], &target, &key).await;
    world.shops[1].poll().await;
    assert_eq!(
        world.shops[1].state(&proposal).await,
        Some(StudyState::Elsewhere)
    );
}

/// An administrator signs who takes part. After a restore it must know the groups that it signed before, or a server could get one that isolates a few members.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restored_administrator_knows_its_members_and_studies() {
    let mut world = World::new(6, false).await;
    let place = Folder::new();
    let target = place.0.join("guild.copy");
    let invitation = world.shops[0]
        .runtime
        .invite(&world.group, "Shop 6")
        .await
        .unwrap()
        .to_string();
    world.shops[0].poll().await;
    let key = copy(&world.shops[0], &target).await;

    let mut guest = Shop::new(Arc::clone(&world.shops[0].clock)).await;
    guest.join(&invitation).await;
    world.shops.push(guest);
    for _ in 0..4 {
        world.round().await;
    }
    assert!(world.everybody_is_in().await);
    let mut signed = Vec::new();
    for members in [[0, 1, 2, 3, 4, 5], [0, 1, 2, 3, 4, 6]] {
        let study = world.approved(study(), &members).await;
        world.wait(HOUR).await;
        world
            .until(&members, &study, |state| {
                !matches!(state, Some(StudyState::Proposed | StudyState::Approved))
            })
            .await;
        signed.push(study);
    }

    move_to_copy(&mut world.shops[0], &target, &key).await;
    world.shops[0].poll().await;
    let groups = world.shops[0].runtime.groups().await.unwrap();
    assert_eq!(groups[0].members.len(), 7);
    assert!(groups[0].invitations.is_empty());
    let studies = world.shops[0].runtime.studies().await.unwrap();
    assert!(signed.iter().all(|id| {
        let mut views = studies.iter();
        views.any(|view| &view.id == id && view.is_administrator)
    }));

    // The two earlier groups and this one together could isolate a few members, so it cannot start.
    let third = world.propose(study()).await;
    let others = [1, 2, 3, 4, 5, 6];
    world.until(&others, &third, |state| state.is_some()).await;
    for number in others {
        world.shops[number]
            .runtime
            .approve(&third, &snapshot(number))
            .await
            .unwrap();
    }
    world.wait(HOUR).await;
    let report = world.shops[0].runtime.poll().await.unwrap();
    assert!(
        report
            .troubles
            .iter()
            .any(|trouble| matches!(trouble.error, Error::UnsafeGroup(_))),
        "{:?}",
        report.troubles
    );
}
