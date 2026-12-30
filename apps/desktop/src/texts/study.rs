//! Texts of the page of one study.

use guild_app::{Exposure, NumbersWords};
use guild_study::{Combine, Field, PeriodUnit, RowUnit};

use super::time::range;
use super::{Detail, Language, texts};
use crate::format::number;
use crate::study::{Mark, Step};

texts! {
    about: title "About this study", "Sobre este estudio";
    asked: title "What is asked", "Lo que se pide";
    asked_line(fields, times): given "{fields}. {times}", "{fields}. {times}";
    row[RowUnit]: line {
        Record: "Each row counts", "Cuenta cada fila";
        Day: "One number for each day", "Un número para cada día";
        Week: "One number for each week", "Un número para cada semana";
        Month: "One number for each month", "Un número para cada mes";
    }
    days_added: line "Several rows of the same day are added", "Varias filas del mismo día se suman";
    days_averaged: line
        "Several rows of the same day are averaged",
        "Varias filas del mismo día se promedian";
    weeks_added: line "Several rows of the same week are added", "Varias filas de la misma semana se suman";
    weeks_averaged: line
        "Several rows of the same week are averaged",
        "Varias filas de la misma semana se promedian";
    months_added: line "Several rows of the same month are added", "Varias filas del mismo mes se suman";
    months_averaged: line
        "Several rows of the same month are averaged",
        "Varias filas del mismo mes se promedian";
    accepted(low, high): line "Accepts from {low} to {high}", "Acepta de {low} a {high}";
    commercial: line "Marked as a price, a sale or a cost", "Marcado como precio, venta o costo";
    not_commercial: line
        "Not marked as a price, a sale or a cost",
        "No está marcado como precio, venta o costo";
    time: label "Time", "Tiempo";
    times[PeriodUnit](first, last): line {
        Month: "Each month from {first} to {last}", "Cada mes de {first} a {last}";
        Quarter: "Each quarter from {first} to {last}", "Cada trimestre de {first} a {last}";
        Year: "Each year from {first} to {last}", "Cada año de {first} a {last}";
    }
    hidden: label "Hidden parts", "Partes ocultas";
    enough[RowUnit](organizations, rows): detail {
        Record:
            "A part with fewer than {organizations} organizations is hidden. An organization counts when it has {rows} rows or more in the part.",
            "Se oculta la parte con menos de {organizations} organizaciones. Una organización cuenta si tiene al menos {rows} filas en esa parte.";
        Day:
            "A part with fewer than {organizations} organizations is hidden. An organization counts when it has {rows} days or more in the part.",
            "Se oculta la parte con menos de {organizations} organizaciones. Una organización cuenta si tiene al menos {rows} días en esa parte.";
        Week:
            "A part with fewer than {organizations} organizations is hidden. An organization counts when it has {rows} weeks or more in the part.",
            "Se oculta la parte con menos de {organizations} organizaciones. Una organización cuenta si tiene al menos {rows} semanas en esa parte.";
        Month:
            "A part with fewer than {organizations} organizations is hidden. An organization counts when it has {rows} months or more in the part.",
            "Se oculta la parte con menos de {organizations} organizaciones. Una organización cuenta si tiene al menos {rows} meses en esa parte.";
    }

    people: title "Who takes part", "Quién participa";
    people_line #(group): given
        "1 organization of {group}", "{count} organizations of {group}";
        "1 organización de {group}", "{count} organizaciones de {group}";
    asked_people_line #(group): given
        "{group}, 1 organization asked", "{group}, {count} organizations asked";
        "{group}, 1 organización invitada", "{group}, {count} organizaciones invitadas";
    group: label "Group", "Grupo";
    server: label "Server", "Servidor";
    invited(count): title "{count} asked", "{count} invitadas";
    participants(count): title "{count} take part", "Participan {count}";
    unknown_people: line "The names are not here yet.", "Los nombres todavía no llegan.";

    stays: title "Stays on this computer", "Se queda en esta computadora";
    file_line #(file): given
        "{file}, 1 column", "{file}, {count} columns";
        "{file}, 1 columna", "{file}, {count} columnas";
    file_open(file, answers): given "{file}. {answers}", "{file}. {answers}";
    no_file_line: line "No file connected", "Sin archivo conectado";
    file: label "File", "Archivo";
    no_file: line
        "To decide, connect the file that has these numbers.",
        "Para decidir, conecta el archivo que tiene estos números.";
    no_file_help: help
        "You see what would leave before you approve.",
        "Antes de aprobar ves lo que saldría de aquí.";
    change: button "Look at the file", "Revisar el archivo";
    leaves: title "Leaves this computer", "Sale de esta computadora";
    most: detail
        "These are your numbers before their protection, and at most these leave. The numbers of a part leave only when enough organizations have data in it. One more number for each part says if you have enough data in it, and it always leaves.\nBefore a number leaves, the app adds random numbers to it that can be removed only from the total of the group. So the server can read that total, and not your number.",
        "Estos son tus números antes de protegerlos, y como máximo salen estos. Los números de una parte salen solo cuando suficientes organizaciones tienen datos en ella. Un número más por cada parte dice si tienes suficientes datos en ella, y ese sale siempre.\nAntes de que un número salga, la aplicación le suma números al azar que solo se pueden quitar del total del grupo. Así el servidor puede leer ese total, y no tu número.";
    other_parts #(): line
        "For 1 other part, the only thing that leaves is that you do not have enough data.",
        "For {count} other parts, the only thing that leaves is that you do not have enough data.";
        "De la otra parte solo sale que no tienes suficientes datos.",
        "De las otras {count} partes solo sale que no tienes suficientes datos.";
    no_parts: line
        "Only that you do not have enough data in any part.",
        "Solo que no tienes suficientes datos en ninguna parte.";
    no_numbers: line
        "The study would get no number of yours.",
        "El estudio no recibiría ningún número tuyo.";
    no_data: label "Not enough data", "Datos insuficientes";
    only_counted: label "Only that you have enough data", "Solo que tienes suficientes datos";
    squares_note: line
        "The squares serve to calculate how different the organizations are.",
        "Los cuadrados sirven para calcular qué tan distintas son las organizaciones.";
    more_parts: button "Show more parts", "Mostrar más partes";
    units[RowUnit]: label {
        Record: "Rows", "Filas";
        Day: "Days", "Días";
        Week: "Weeks", "Semanas";
        Month: "Months", "Meses";
    }

    column_study: label "Study", "Estudio";
    column_title: label "Title", "Título";
    column_first_sent: label "First number left", "Salió el primer número";
    column_last_sent: label "Last number left", "Salió el último número";
    column_measure: label "Number", "Número";
    column_unit: label "Unit", "Unidad";
    column_counted: label "Counted", "Contado";
    column_has_data: label "Has data", "Tiene datos";
    column_sum: label "Sum", "Suma";
    column_squares: label "Sum of the squares", "Suma de los cuadrados";
    column_average: label "Average", "Promedio";
    column_average_square: label "Square of the average", "Cuadrado del promedio";

    sees: title "Who sees what", "Quién ve qué";
    server_sees: detail
        "The names of the group and of its organizations, their public keys, who approves, who takes part and who stops, when and from which network address, this study, and the totals and counts of the group. Not your numbers, except in the cases below.",
        "Los nombres del grupo y de sus organizaciones, sus claves públicas, quién aprueba, quién participa y quién se sale, cuándo y desde qué dirección de red, este estudio, y los totales y conteos del grupo. No ve tus números, salvo en los casos de abajo.";
    members: label "Organizations", "Organizaciones";
    members_see(unit): detail
        "Who takes part, how many approved, and the result: the averages, how different the organizations are, how many there are, and the total of {unit}. The program of each organization can also know which ones approved, although the app shows only how many. Not your numbers, except in the cases below.",
        "Quién participa, cuántas aprobaron, y el resultado: los promedios, qué tan distintas son las organizaciones, cuántas hay y el total de {unit}. El programa de cada organización también puede saber cuáles aprobaron, aunque la aplicación solo muestra cuántas. No ven tus números, salvo en los casos de abajo.";
    administrator: label "Administrator", "Quien administra";
    administrator_sees: detail
        "Every study of the group, who approved it and who takes part. The result, only when the organization of the administrator takes part. The program of the administrator signs the list of the ones that approved.",
        "Todos los estudios del grupo, quién los aprobó y quién participa. El resultado, solo cuando su organización participa. El programa de quien administra firma la lista de las que aprobaron.";

    exposed: title "What the others can still find out", "Lo que otros todavía pueden averiguar";
    unit_words[RowUnit]: label {
        Record: "rows", "filas";
        Day: "days", "días";
        Week: "weeks", "semanas";
        Month: "months", "meses";
    }
    others_together: line
        "If all the other organizations join their numbers, they can calculate yours.",
        "Si todas las demás organizaciones juntan sus números, pueden calcular los tuyos.";
    member_list: detail
        "Somebody could add invented organizations and leave yours as the only real one. Look if you know the names of the organizations that take part.",
        "Alguien podría agregar organizaciones inventadas y dejar a la tuya como la única real. Revisa si conoces los nombres de las que participan.";
    counts: detail
        "The group sees how many organizations have data in each part. Together with what they know, this can show if yours has data there.\nIf your connection ends in the middle of the study, the change of these counts shows it too. The server can end your connection.",
        "El grupo ve cuántas organizaciones tienen datos en cada parte. Junto con lo que ya saben, eso puede mostrar si la tuya tiene datos ahí.\nSi tu conexión se corta a la mitad del estudio, el cambio de estos conteos también lo muestra. El servidor puede cortar tu conexión.";
    rows(unit): line
        "The group sees how many {unit} each visible part has in total.",
        "El grupo ve el total de {unit} de cada parte visible.";
    large_member(unit): detail
        "If most of the {unit} of a part are yours, its average of all {unit} describes mostly your organization.",
        "Si casi todo el total de {unit} de una parte es de tu organización, el promedio que junta todo ({unit}) describe sobre todo a la tuya.";
    few_averages: detail
        "With few organizations in a part, their average and how different they are leave few possible values for each one. Somebody who knows the averages of some of them can come close to yours.",
        "Con pocas organizaciones en una parte, su promedio y qué tan distintas son dejan pocos valores posibles para cada una. Quien conoce los promedios de algunas puede acercarse al tuyo.";
    false_count: detail
        "An organization that lies can say that it has data in a part where it has none. Then a part with too few organizations opens. If yours is the only real one in that part, its result shows your numbers.",
        "Una organización que miente puede decir que tiene datos en una parte donde no los tiene. Entonces se abre una parte con muy pocas organizaciones. Si la tuya es la única real en esa parte, su resultado muestra tus números.";
    participation: line
        "The server and the group know that you take part.",
        "El servidor y el grupo saben que participas.";
    helpers: detail
        "If the server and one third of the organizations or more secretly work together, they could read your numbers. Look at who runs the server and who is in the group.",
        "Si el servidor y un tercio o más de las organizaciones se ponen de acuerdo en secreto, podrían leer tus números. Revisa quién opera el servidor y quién está en el grupo.";

    connect_to_see: line
        "Connect a file to see what would leave",
        "Conecta un archivo para ver qué saldría";
    answer_to_see: line
        "Answer the questions about the file to see what would leave",
        "Responde las preguntas sobre el archivo para ver qué saldría";
    parts_list: label "Parts", "Partes";
    leaves_line #(numbers): line
        "At most {numbers} numbers in 1 part leave, each one protected first.",
        "At most {numbers} numbers in {count} parts leave, each one protected first.";
        "Como máximo salen {numbers} números en 1 parte, cada uno protegido antes de salir.",
        "Como máximo salen {numbers} números en {count} partes, cada uno protegido antes de salir.";
    server_line: line
        "The study, names, public keys, who approves, takes part or stops, when, network address and totals.",
        "El estudio, nombres, claves, quién aprueba, participa o se sale, cuándo, dirección de red y totales.";
    members_line(unit): line
        "Who takes part, which ones approved, and the result with its counts and the total of {unit}.",
        "Quién participa, cuáles aprobaron, y el resultado con sus conteos y el total de {unit}.";
    administrator_line: line
        "Every study, who approved it and takes part, and the result when its own organization takes part.",
        "Cada estudio, quién lo aprobó y quién participa, y el resultado si su organización participa.";
    except_line: line
        "The server, administrator and organizations do not see your numbers, except in the cases below.",
        "El servidor, quien administra y las organizaciones no ven tus números, salvo en los casos de abajo.";
    member_list_line: line
        "Invented organizations could leave yours as the one real organization.",
        "Organizaciones inventadas podrían dejar a la tuya como la única real.";
    counts_line: line
        "The group sees how many organizations have data in each part, which can show if yours has data.",
        "El grupo ve cuántas organizaciones tienen datos en cada parte, y eso puede mostrar si la tuya tiene.";
    large_member_line(unit): line
        "If most {unit} of a part are yours, the average over all of them describes mostly you.",
        "Si la mayoría de {unit} de una parte es tuya, su promedio total te describe sobre todo a ti.";
    few_averages_line: line
        "With few organizations in a part, somebody can come close to your average.",
        "Con pocas organizaciones en una parte, alguien puede acercarse a tu promedio.";
    false_count_line: line
        "An organization that lies can make a result show your numbers.",
        "Una organización que miente puede hacer que un resultado muestre tus números.";
    helpers_line: line
        "The server and one third or more of the organizations, working together, could read your numbers.",
        "El servidor y un tercio o más de las organizaciones, de acuerdo entre sí, podrían leer tus números.";

    unseen_parts #(): line
        "“Show more parts” leads to 1 more part with data of yours.",
        "“Show more parts” leads to {count} more parts with data of yours.";
        "“Mostrar más partes” lleva a 1 parte más con datos tuyos.",
        "“Mostrar más partes” lleva a {count} partes más con datos tuyos.";
    approve: button "Approve and take part", "Aprobar y participar";
    decline: button "Do not take part", "No participar";
    definition: label "The exact text that you approve", "El texto exacto que apruebas";
    definition_text: label "Text", "Texto";
    definition_note: help
        "The computers compare this text, so every organization approves the same study. Its numbers have no decimal point, so 2000000 can mean 20,000.00.",
        "Las computadoras comparan este texto, así que todas las organizaciones aprueban el mismo estudio. Sus números no llevan punto decimal, así que 2000000 puede ser 20,000.00.";
    identifier: label "Identifier", "Identificador";

    stop: button "Stop taking part", "Dejar de participar";
    stop_title: title "Stop taking part?", "¿Dejar de participar?";
    stop_note: detail
        "Your organization leaves this study and does not get its result. It cannot come back to it. Numbers that already left can still count in the result of the group.",
        "Tu organización sale de este estudio y no recibe su resultado. No puede regresar a él. Los números que ya salieron todavía pueden contar en el resultado del grupo.";
    start: button "Start now", "Iniciar ahora";
    start_title: line
        "Start with the organizations that are ready?",
        "¿Iniciar con las organizaciones que están listas?";
    start_note(ready, invited): detail
        "{ready} of {invited} organizations are ready. The others stay out of this study.",
        "{ready} de {invited} organizaciones están listas. Las demás quedan fuera de este estudio.";
    start_without_own: detail
        "Yours is not ready either, because you have not approved. It stays out too.",
        "La tuya tampoco está lista, porque no has aprobado. También queda fuera.";
    withdraw: button "Withdraw the study", "Retirar el estudio";
    withdraw_title: title "Withdraw the study?", "¿Retirar el estudio?";
    withdraw_note: detail
        "It ends for the whole group. You can propose it again.",
        "Termina para todo el grupo. Puedes proponerlo otra vez.";
    cancel: button "Go back", "Volver";

    side_decision: title "Your decision", "Tu decisión";
    side_study: title "This study", "Este estudio";
    steps[Step]: label {
        Decide: "Decide", "Decidir";
        Wait: "Wait for the others", "Esperar a las demás";
        Calculate: "Calculate", "Calcular";
        Result: "Result", "Resultado";
    }
    marks[Mark]: label {
        NeedsDecision: "Needs your decision", "Necesita tu decisión";
        WaitsForOthers: "Waits for the others", "Espera a las demás";
        Working: "The computers are working", "Las computadoras trabajan";
        HasResult: "Has its result", "Tiene su resultado";
        SaidNo: "You said no", "Dijiste que no";
        NotDecided: "Not decided in time", "Sin decisión a tiempo";
        WithoutYou: "Without your organization", "Sin tu organización";
        Elsewhere: "On another computer", "En otra computadora";
        NoResult: "No result", "Sin resultado";
    }
    connect: button "Connect a file", "Conectar un archivo";
    answer #(): button
        "Answer 1 question", "Answer {count} questions";
        "Responder 1 pregunta", "Responder {count} preguntas";
    again: button "Decide again", "Decidir de nuevo";
    needs_numbers: line
        "You can approve when the app can show what would leave.",
        "Puedes aprobar cuando la aplicación pueda mostrar lo que saldría.";
    start_needs(required): line
        "The study can start when {required} organizations are ready.",
        "El estudio puede iniciar cuando {required} organizaciones estén listas.";
}

/// Says how several rows of one unit become one number. A row alone needs no sentence.
pub fn combine(language: Language, row: RowUnit, combine: Combine) -> Option<&'static str> {
    Some(match (row, combine) {
        (RowUnit::Record, _) => return None,
        (RowUnit::Day, Combine::Sum) => days_added(language),
        (RowUnit::Day, Combine::Mean) => days_averaged(language),
        (RowUnit::Week, Combine::Sum) => weeks_added(language),
        (RowUnit::Week, Combine::Mean) => weeks_averaged(language),
        (RowUnit::Month, Combine::Sum) => months_added(language),
        (RowUnit::Month, Combine::Mean) => months_averaged(language),
    })
}

/// Says one thing that the others can find out.
pub fn exposure(language: Language, exposure: Exposure, row: RowUnit) -> Detail {
    let unit = unit_words(language, row);
    let text: Detail = match exposure {
        Exposure::OthersTogether => others_together(language).into(),
        Exposure::MemberList => member_list(language),
        Exposure::Counts => counts(language),
        Exposure::Rows => return rows(language, unit).into(),
        Exposure::LargeMember => return large_member(language, unit),
        Exposure::FewAverages => few_averages(language),
        Exposure::FalseCount => false_count(language),
        Exposure::Participation => participation(language).into(),
        Exposure::Helpers => helpers(language),
    };
    text
}

/// The line in sight of one thing that the others can find out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExposureLine {
    pub text: String,
    /// The line is the whole text, so nothing opens under it.
    pub is_whole: bool,
}

/// Says one thing that the others can find out in one line. `exposure` gives the whole text.
pub fn exposure_line(language: Language, exposure: Exposure, row: RowUnit) -> ExposureLine {
    let unit = unit_words(language, row);
    let short = |text: &str| ExposureLine {
        text: text.to_owned(),
        is_whole: false,
    };
    let whole = |text: String| ExposureLine {
        text,
        is_whole: true,
    };
    match exposure {
        Exposure::OthersTogether => whole(others_together(language).to_owned()),
        Exposure::MemberList => short(member_list_line(language)),
        Exposure::Counts => short(counts_line(language)),
        Exposure::Rows => whole(rows(language, unit)),
        Exposure::LargeMember => short(&large_member_line(language, unit)),
        Exposure::FewAverages => short(few_averages_line(language)),
        Exposure::FalseCount => short(false_count_line(language)),
        Exposure::Participation => whole(participation(language).to_owned()),
        Exposure::Helpers => short(helpers_line(language)),
    }
}

/// Writes a value with its unit.
pub fn with_unit(value: &str, unit: &str) -> String {
    match unit {
        "%" => format!("{value}%"),
        _ => format!("{value} {unit}"),
    }
}

/// The lowest and the highest value that a study accepts. The study has them in its smallest unit.
pub fn limits(field: &Field) -> [String; 2] {
    [field.min, field.max].map(|value| {
        #[expect(
            clippy::cast_precision_loss,
            reason = "the limits of a study are far below the exact integers of a float"
        )]
        let value = value as f64 / 10_f64.powi(field.decimals.into());
        number(value, field.decimals.into())
    })
}

/// Both limits in one text, such as `from 0.00 to 500.00 USD`.
pub fn limits_range(language: Language, field: &Field) -> String {
    let [low, high] = limits(field);
    range(language, low, with_unit(&high, &field.unit))
}

/// The words of the numbers of this organization in a file.
pub fn file_words(language: Language) -> NumbersWords {
    NumbersWords {
        study: column_study(language).to_owned(),
        title: column_title(language).to_owned(),
        group: group(language).to_owned(),
        server: server(language).to_owned(),
        first_sent: column_first_sent(language).to_owned(),
        last_sent: column_last_sent(language).to_owned(),
        period: time(language).to_owned(),
        measure: column_measure(language).to_owned(),
        unit: column_unit(language).to_owned(),
        counted: column_counted(language).to_owned(),
        has_data: column_has_data(language).to_owned(),
        rows: units(language, RowUnit::Record).to_owned(),
        sum: column_sum(language).to_owned(),
        squares: column_squares(language).to_owned(),
        average: column_average(language).to_owned(),
        average_square: column_average_square(language).to_owned(),
    }
}
