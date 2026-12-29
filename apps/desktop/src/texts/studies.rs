//! Texts of the list of studies: where each one is, and what happens next.

use guild_app::{Situation, StudyLine};
use guild_member::Stop;
use guild_protocol::{Attempt, Failure, Sum};

use super::faults::stop;
use super::{Language, texts};
use crate::format::{count, day, distance, moment};

texts! {
    none:
        "There are no studies yet. When the administrator of your group proposes one, it appears here.",
        "Todavía no hay estudios. Cuando quien administra tu grupo proponga uno, aparece aquí.";
    none_proposed:
        "There are no studies yet. You can propose one to your group.",
        "Todavía no hay estudios. Puedes proponer uno a tu grupo.";
    decide: "Your decision", "Tu decisión";
    current: "In progress", "En curso";
    ended: "Ended", "Terminados";

    news_decide #():
        "A study needs your decision", "{count} studies need your decision";
        "Un estudio necesita tu decisión", "{count} estudios necesitan tu decisión";
    news_result #():
        "A study has its result", "{count} studies have their result";
        "Un estudio tiene su resultado", "{count} estudios tienen su resultado";

    proposed(moment): "Decide by {moment}", "Tienes hasta el {moment} para decidir";
    proposed_in(moment, distance):
        "Decide by {moment} ({distance})",
        "Tienes hasta el {moment} para decidir ({distance})";
    missed(day): "The time to decide ended on {day}", "El tiempo para decidir terminó el {day}";
    declined: "You do not take part", "No participas";
    open(ready, invited):
        "{ready} of {invited} organizations are ready",
        "{ready} de {invited} organizaciones están listas";
    open_unknown: "Waits for the organizations", "Espera a las organizaciones";
    approved(ready, invited):
        "You approved. {ready} of {invited} organizations are ready",
        "Aprobaste. {ready} de {invited} organizaciones están listas";
    approved_unknown: "You approved", "Aprobaste";
    left_out: "The study started without your organization", "El estudio empezó sin tu organización";
    elsewhere:
        "Your organization took part from another computer, or before this one came back from a copy. This computer has no record of it",
        "Tu organización participó desde otra computadora, o antes de recuperar esta con una copia. Esta computadora no tiene el registro";
    running:
        "The computers are working on it. Keep the app open",
        "Las computadoras están trabajando en él. Deja la aplicación abierta";
    stopped: "Your organization stopped", "Tu organización dejó de participar";
    stopped_alone:
        "The app took your organization out",
        "La aplicación sacó a tu organización";
    done(count): "Result with {count} organizations", "Resultado con {count} organizaciones";
    done_unknown: "The result is here", "El resultado está aquí";
    finished: "The organizations have the result", "Las organizaciones tienen el resultado";
    failed: "There is no result", "No hay resultado";
    expired:
        "The result is not available any more. Your computer was off for too long",
        "El resultado ya no está disponible. Tu computadora estuvo apagada demasiado tiempo";

    starts(moment, required):
        "It starts when all are ready. If not, it starts on {moment} with the ones that are ready, if they are {required} or more.",
        "Empieza cuando todas estén listas. Si no, empieza el {moment} con las que estén listas, si son {required} o más.";
    starts_with_all(moment):
        "It starts when all are ready. If one is missing on {moment}, there is no result.",
        "Empieza cuando todas estén listas. Si falta una el {moment}, no hay resultado.";
    all_ready:
        "All are ready, so it starts by itself as soon as the computer of the administrator is on.",
        "Todas están listas, así que empieza solo en cuanto la computadora de quien administra el grupo esté encendida.";
    late:
        "The time to approve has ended. The study starts when the computer of the administrator is on.",
        "El plazo para aprobar terminó. El estudio empieza cuando la computadora de quien administra el grupo esté encendida.";
    working[Sum]: {
        Counts:
            "The computers are counting how many organizations have data in each part.",
            "Las computadoras cuentan cuántas organizaciones tienen datos en cada parte.";
        Values:
            "The computers are adding the protected numbers.",
            "Las computadoras suman los números protegidos.";
    }
    working_again:
        "The first time did not work, so they do it again.",
        "La primera vez no funcionó, así que lo hacen de nuevo.";
    can_return(moment, distance):
        "Computers that are off have until {moment} to come back ({distance}).",
        "Las computadoras apagadas tienen hasta el {moment} para volver ({distance}).";
    usually:
        "If all the computers are on, it usually ends in a few minutes.",
        "Si todas las computadoras están encendidas, por lo común termina en unos minutos.";
    background:
        "You can make the window small and use the computer for other things.",
        "Puedes minimizar la ventana y usar la computadora para otras cosas.";

    failure[Failure]: {
        Withdrawn: "The administrator withdrew it.", "Quien administra el grupo lo retiró.";
        NotStarted:
            "The administrator did not start it in time.",
            "Quien administra el grupo no lo inició a tiempo.";
        TooFewApprovals:
            "Too few organizations approved it.",
            "Muy pocas organizaciones lo aprobaron.";
        TooFewMembers: "Too many computers were off.", "Demasiadas computadoras estaban apagadas.";
        Refused:
            "Too many organizations stopped, for example because an earlier study asked for the same data. Another study can ask for other months or other numbers.",
            "Demasiadas organizaciones dejaron de participar, por ejemplo porque un estudio anterior pidió los mismos datos. Otro estudio puede pedir otros meses u otros números.";
        NothingVisible:
            "No part of the result has enough organizations.",
            "Ninguna parte del resultado tiene suficientes organizaciones.";
        Damaged:
            "An organization sent something that damaged the total.",
            "Una organización envió algo que dañó el total.";
    }
}

/// Says where a study is. The reason of an end is in [`reason`].
pub fn situation(language: Language, study: &StudyLine, now: i64) -> String {
    let invited = count(study.invited);
    let text = match study.situation {
        Situation::Proposed => {
            let deadline = moment(language, study.deadline);
            return match distance(language, study.deadline, now) {
                Some(distance) => proposed_in(language, deadline, distance),
                None => proposed(language, deadline),
            };
        }
        Situation::Missed => return missed(language, day(language, study.deadline)),
        Situation::Open => match study.approvals {
            Some(ready) => return open(language, count(ready), invited),
            None => open_unknown(language),
        },
        Situation::Approved => match study.approvals {
            Some(ready) => return approved(language, count(ready), invited),
            None => approved_unknown(language),
        },
        Situation::Done => match study.participants {
            Some(participants) => return done(language, count(participants)),
            None => done_unknown(language),
        },
        Situation::Declined => declined(language),
        Situation::LeftOut => left_out(language),
        Situation::Elsewhere => elsewhere(language),
        Situation::Running => running(language),
        Situation::Stopped {
            reason: Stop::Person,
        } => stopped(language),
        Situation::Stopped { .. } => stopped_alone(language),
        Situation::Finished => finished(language),
        Situation::Failed { .. } => failed(language),
        Situation::Expired => expired(language),
    };
    text.to_owned()
}

/// Says what happens next, while a person can only wait.
pub fn next(language: Language, study: &StudyLine, now: i64) -> Vec<String> {
    match study.situation {
        Situation::Open | Situation::Approved => vec![next_start(language, study, now)],
        Situation::Running => next_result(language, study, now),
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

fn next_start(language: Language, study: &StudyLine, now: i64) -> String {
    if now >= study.deadline {
        return late(language).to_owned();
    }
    if study.approvals.is_some_and(|ready| ready >= study.invited) {
        return all_ready(language).to_owned();
    }
    let deadline = moment(language, study.deadline);
    if study.required >= study.invited {
        starts_with_all(language, deadline)
    } else {
        starts(language, deadline, count(study.required))
    }
}

fn next_result(language: Language, study: &StudyLine, now: i64) -> Vec<String> {
    let mut sentences = Vec::new();
    if let Some(work) = &study.work {
        sentences.push(working(language, work.sum).to_owned());
        if work.attempt == Attempt::Second {
            sentences.push(working_again(language).to_owned());
        }
        if let Some(distance) = distance(language, work.end, now).filter(|_| work.end > now) {
            sentences.push(can_return(language, moment(language, work.end), distance));
        }
        sentences.push(usually(language).to_owned());
    }
    if study.can_stop {
        sentences.push(background(language).to_owned());
    }
    sentences
}

/// Says why a study ended without a result for this organization.
pub fn reason(language: Language, situation: Situation) -> Option<&'static str> {
    match situation {
        Situation::Stopped { reason } => Some(stop(language, reason)),
        Situation::Failed { reason } => Some(failure(language, reason)),
        Situation::Open
        | Situation::Proposed
        | Situation::Missed
        | Situation::Declined
        | Situation::Approved
        | Situation::LeftOut
        | Situation::Elsewhere
        | Situation::Running
        | Situation::Done
        | Situation::Finished
        | Situation::Expired => None,
    }
}
