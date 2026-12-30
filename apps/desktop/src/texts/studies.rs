//! Texts of the list of studies: where each one is, and what happens next.

use gpui::SharedString;
use guild_app::{Situation, StudyLine};
use guild_member::Stop;
use guild_protocol::{Attempt, Failure, Sum};

use super::faults::{stop, stop_line};
use super::{Detail, Language, texts};
use crate::format::{count, day, distance, moment};

texts! {
    none(group): line
        "The studies that the administrator of {group} proposes appear here.",
        "Aquí aparecen los estudios que propone quien administra {group}.";
    invite_to(group, min): line
        "Invite organizations to {group}: a study needs at least {min}.",
        "Invita a organizaciones a {group}: un estudio necesita al menos {min}.";
    ready_for_first: line
        "Your group is ready for its first study.",
        "Tu grupo está listo para su primer estudio.";
    all(count): button "Show all {count}", "Mostrar los {count}";
    ready_of(ready, invited): label "{ready} of {invited} ready", "{ready} de {invited} listas";
    result: label "Result", "Resultado";
    delivered: label "Finished", "Terminado";
    decide: title "Your decision", "Tu decisión";
    current: title "In progress", "En curso";
    ended: title "Ended", "Terminados";

    news_decide #(): title
        "A study needs your decision", "{count} studies need your decision";
        "Un estudio necesita tu decisión", "{count} estudios necesitan tu decisión";
    news_result #(): title
        "A study has its result", "{count} studies have their result";
        "Un estudio tiene su resultado", "{count} estudios tienen su resultado";

    proposed(moment): line "Decide by {moment}", "Tienes hasta el {moment} para decidir";
    proposed_in(moment, distance): line
        "Decide by {moment} ({distance})",
        "Tienes hasta el {moment} para decidir ({distance})";
    missed(day): line "The time to decide ended on {day}", "El tiempo para decidir terminó el {day}";
    declined: line "You do not take part", "No participas";
    open(ready, invited): line
        "{ready} of {invited} organizations are ready",
        "{ready} de {invited} organizaciones están listas";
    open_unknown: line "Waits for the organizations", "Espera a las organizaciones";
    approved(ready, invited): line
        "You approved, and {ready} of {invited} organizations are ready",
        "Aprobaste, y {ready} de {invited} organizaciones están listas";
    approved_unknown: line "You approved", "Aprobaste";
    left_out: line "The study started without your organization", "El estudio empezó sin tu organización";
    elsewhere: line
        "Your organization took part, but this computer has no record of it",
        "Tu organización participó, pero esta computadora no tiene el registro";
    elsewhere_why: line
        "It was from another computer, or before this one came back from a copy.",
        "Fue desde otra computadora, o antes de recuperar esta con una copia.";
    running: line
        "The computers are working on it: keep the app open",
        "Las computadoras están trabajando en él: deja la aplicación abierta";
    stopped: line "Your organization stopped", "Tu organización dejó de participar";
    stopped_alone: line
        "The app took your organization out",
        "La aplicación sacó a tu organización";
    done(count): line "Result with {count} organizations", "Resultado con {count} organizaciones";
    done_unknown: line "The result is here", "El resultado está aquí";
    finished: line "The organizations have the result", "Las organizaciones tienen el resultado";
    failed: line "There is no result", "No hay resultado";
    expired: line "The result is not available any more", "El resultado ya no está disponible";
    expired_why: line
        "Your computer was off for too long.",
        "Tu computadora estuvo apagada demasiado tiempo.";

    starts_when_all: line "It starts when all are ready.", "Empieza cuando todas estén listas.";
    or_starts(moment, required): line
        "If not, it starts on {moment} with the ready ones, if they are {required} or more.",
        "Si no, empieza el {moment} con las que estén listas, si son {required} o más.";
    or_ends(moment): line
        "If one is missing on {moment}, there is no result.",
        "Si falta una el {moment}, no hay resultado.";
    all_ready: line
        "All are ready, so it starts as soon as the computer of the administrator is on.",
        "Todas están listas: empieza en cuanto esté encendida la computadora de quien administra.";
    late: line
        "The time to approve ended, so it starts when the computer of the administrator is on.",
        "El plazo terminó: empieza cuando esté encendida la computadora de quien administra.";
    working[Sum]: line {
        Counts:
            "The computers are counting how many organizations have data in each part.",
            "Las computadoras cuentan cuántas organizaciones tienen datos en cada parte.";
        Values:
            "The computers are adding the protected numbers.",
            "Las computadoras suman los números protegidos.";
    }
    working_again: line
        "The first time did not work, so they do it again.",
        "La primera vez no funcionó, así que lo hacen de nuevo.";
    can_return(moment, distance): detail
        "Computers that are off have until {moment} to come back ({distance}).",
        "Las computadoras apagadas tienen hasta el {moment} para volver ({distance}).";
    usually: line
        "If all the computers are on, it usually ends in a few minutes.",
        "Si todas las computadoras están encendidas, por lo común termina en unos minutos.";
    background: line
        "You can make the window small and use the computer for other things.",
        "Puedes minimizar la ventana y usar la computadora para otras cosas.";

    failure[Failure]: line {
        Withdrawn: "The administrator withdrew it.", "Quien administra el grupo lo retiró.";
        NotStarted:
            "The administrator did not start it in time.",
            "Quien administra el grupo no lo inició a tiempo.";
        TooFewApprovals:
            "Too few organizations approved it.",
            "Muy pocas organizaciones lo aprobaron.";
        TooFewMembers: "Too many computers were off.", "Demasiadas computadoras estaban apagadas.";
        Refused:
            "Too many organizations stopped, for example because an earlier study asked for the same data.",
            "Demasiadas organizaciones se detuvieron, quizá porque un estudio anterior pidió lo mismo.";
        NothingVisible:
            "No part of the result has enough organizations.",
            "Ninguna parte del resultado tiene suficientes organizaciones.";
        Damaged:
            "An organization sent something that damaged the total.",
            "Una organización envió algo que dañó el total.";
    }
    refused_do: line
        "Another study can ask for other months or other numbers.",
        "Otro estudio puede pedir otros meses u otros números.";
}

/// Says where a study is. The reason of an end is in [`reason`].
pub fn situation(language: Language, study: &StudyLine, now: i64) -> SharedString {
    let l = language;
    let invited = count(study.invited);
    match study.situation {
        Situation::Proposed => {
            let deadline = moment(l, study.deadline);
            match distance(l, study.deadline, now) {
                Some(distance) => proposed_in(l, deadline, distance).into(),
                None => proposed(l, deadline).into(),
            }
        }
        Situation::Missed => missed(l, day(l, study.deadline)).into(),
        Situation::Open => match study.approvals {
            Some(ready) => open(l, count(ready), invited).into(),
            None => open_unknown(l).into(),
        },
        Situation::Approved => match study.approvals {
            Some(ready) => approved(l, count(ready), invited).into(),
            None => approved_unknown(l).into(),
        },
        Situation::Done => match study.participants {
            Some(participants) => done(l, count(participants)).into(),
            None => done_unknown(l).into(),
        },
        Situation::Declined => declined(l).into(),
        Situation::LeftOut => left_out(l).into(),
        Situation::Elsewhere => elsewhere(l).into(),
        Situation::Running => running(l).into(),
        Situation::Stopped {
            reason: Stop::Person,
        } => stopped(l).into(),
        Situation::Stopped { .. } => stopped_alone(l).into(),
        Situation::Finished => finished(l).into(),
        Situation::Failed { .. } => failed(l).into(),
        Situation::Expired => expired(l).into(),
    }
}

/// Says what happens next, or what a person can do after an end, in at most two lines. `more` has the rest.
pub fn next(language: Language, study: &StudyLine, now: i64) -> Vec<SharedString> {
    match study.situation {
        Situation::Open | Situation::Approved => next_start(language, study, now),
        Situation::Running => next_result(language, study),
        Situation::Failed {
            reason: Failure::Refused,
        } => vec![refused_do(language).into()],
        Situation::Proposed
        | Situation::Missed
        | Situation::Declined
        | Situation::LeftOut
        | Situation::Elsewhere
        | Situation::Stopped { .. }
        | Situation::Done
        | Situation::Finished
        | Situation::Failed { .. }
        | Situation::Expired => Vec::new(),
    }
}

fn next_start(language: Language, study: &StudyLine, now: i64) -> Vec<SharedString> {
    if now >= study.deadline {
        return vec![late(language).into()];
    }
    if study.approvals.is_some_and(|ready| ready >= study.invited) {
        return vec![all_ready(language).into()];
    }
    let deadline = moment(language, study.deadline);
    let otherwise = if study.required >= study.invited {
        or_ends(language, deadline)
    } else {
        or_starts(language, deadline, count(study.required))
    };
    vec![starts_when_all(language).into(), otherwise.into()]
}

fn next_result(language: Language, study: &StudyLine) -> Vec<SharedString> {
    let mut sentences = Vec::new();
    if let Some(work) = &study.work {
        sentences.push(working(language, work.sum).into());
        if work.attempt == Attempt::Second {
            sentences.push(working_again(language).into());
        }
    } else if study.can_stop {
        sentences.push(background(language).into());
    }
    sentences
}

/// Says the rest, one step deeper than `reason` and `next`. About a study that runs: how long the others have, how long it takes, and what the person can do in that time. About a study that the app left: the whole reason.
pub fn more(language: Language, study: &StudyLine, now: i64) -> Option<Detail> {
    match study.situation {
        Situation::Running => more_result(language, study, now),
        Situation::Stopped { reason } => says_more(reason).then(|| stop(language, reason)),
        _ => None,
    }
}

fn more_result(language: Language, study: &StudyLine, now: i64) -> Option<Detail> {
    // Without a work, `next` says what there is to say.
    let work = study.work.as_ref()?;
    let mut sentences: Vec<Detail> = Vec::new();
    if let Some(distance) = distance(language, work.end, now).filter(|_| work.end > now) {
        sentences.push(can_return(language, moment(language, work.end), distance));
    }
    sentences.push(usually(language).into());
    if study.can_stop {
        sentences.push(background(language).into());
    }
    sentences.into_iter().reduce(Detail::then)
}

/// Whether the whole reason of a stop says more than its line.
fn says_more(reason: Stop) -> bool {
    match reason {
        Stop::FewMembersDiffer | Stop::OtherDivision | Stop::MissingRecord => true,
        Stop::Person | Stop::Combination | Stop::OtherNumbers | Stop::Contradiction => false,
    }
}

/// Says in one line why a study ended without a result for this organization.
pub fn reason(language: Language, situation: Situation) -> Option<&'static str> {
    match situation {
        Situation::Stopped { reason } => Some(stop_line(language, reason)),
        Situation::Failed { reason } => Some(failure(language, reason)),
        Situation::Elsewhere => Some(elsewhere_why(language)),
        Situation::Expired => Some(expired_why(language)),
        Situation::Open
        | Situation::Proposed
        | Situation::Missed
        | Situation::Declined
        | Situation::Approved
        | Situation::LeftOut
        | Situation::Running
        | Situation::Done
        | Situation::Finished => None,
    }
}
