//! Texts of the result of a study.

use guild_app::ResultWords;
use guild_study::{PeriodUnit, RowUnit};

use super::{Language, texts};

texts! {
    title: label "Result", "Resultado";
    you: label "You", "Tú";
    group: label "Average of the group", "Promedio del grupo";
    all[RowUnit]: label {
        Record: "Average of all rows", "Promedio de todas las filas";
        Day: "Average of all days", "Promedio de todos los días";
        Week: "Average of all weeks", "Promedio de todas las semanas";
        Month: "Average of all months", "Promedio de todos los meses";
    }
    most: label "Most organizations", "La mayoría";
    most_help: label "how is it calculated?", "¿cómo se calcula?";
    most_note: detail
        "The group average is the average of the averages of the organizations, so a large one does not count more. An organization counts in a part only when it has enough data there.\nThe colored band goes one standard deviation below and above it. Usually, about two of every three organizations are inside.",
        "El promedio del grupo es el promedio de los promedios de las organizaciones, así que una grande no pesa más. Una organización cuenta en una parte solo cuando tiene suficientes datos ahí.\nLa franja de color va de una desviación estándar por debajo a una por encima. Por lo común, unas dos de cada tres organizaciones quedan dentro.";
    range(low, high): label "{low} to {high}", "{low} a {high}";
    difference: label "Your difference", "Tu diferencia";
    same: label "about the same", "casi igual";
    more(percent): label "{percent}% more", "{percent}% más";
    less(percent): label "{percent}% less", "{percent}% menos";
    points(value): label "{value} percentage points", "{value} puntos porcentuales";
    over_months #(): line
        "For the only month with both numbers", "For the {count} months with both numbers";
        "En el único mes con ambos números", "En los {count} meses con ambos números";
    over_quarters #(): line
        "For the only quarter with both numbers", "For the {count} quarters with both numbers";
        "En el único trimestre con ambos números", "En los {count} trimestres con ambos números";
    over_years #(): line
        "For the only year with both numbers", "For the {count} years with both numbers";
        "En el único año con ambos números", "En los {count} años con ambos números";
    higher_in_all: line "You are higher in all of them.", "Estás por encima en todos.";
    lower_in_all: line "You are lower in all of them.", "Estás por debajo en todos.";
    higher_in(some): line "You are higher in {some} of them.", "Estás por encima en {some} de ellos.";
    lower_in(some): line "You are lower in {some} of them.", "Estás por debajo en {some} de ellos.";
    far: line
        "With a difference this large, check that your column means the same as in the study.",
        "Con una diferencia tan grande, revisa que tu columna signifique lo mismo que en el estudio.";
    organizations(count): label "{count} organizations", "{count} organizaciones";
    organizations_from(least, most): label
        "{least} to {most} organizations",
        "De {least} a {most} organizaciones";
    too_few: label "Too few participants", "Muy pocos participantes";
    too_few_in(periods): given "Too few participants: {periods}", "Muy pocos participantes: {periods}";
    hidden_parts #(): title
        "1 part has too few participants", "{count} parts have too few participants";
        "1 parte tiene muy pocos participantes", "{count} partes tienen muy pocos participantes";
    others: title "Parts without your numbers", "Partes sin tus números";
    no_own: line
        "This result has no number of your organization.",
        "Este resultado no tiene ningún número de tu organización.";
    no_own_here: label "You have no number here", "No tienes número aquí";
    table: label "Table", "Tabla";

    column_period: label "Time", "Tiempo";
    column_group: label "Group", "Grupo";
    column_low: label "Most organizations from", "La mayoría va de";
    column_high: label "to", "a";
    column_organizations: label "Organizations", "Organizaciones";

    measure: label "Number", "Número";
    unit: label "Unit", "Unidad";
    deviation: label
        "Standard deviation between organizations",
        "Desviación estándar entre organizaciones";
    own_average: label "Your average", "Tu promedio";
    group_rows[RowUnit]: label {
        Record: "Rows of the group", "Filas del grupo";
        Day: "Days of the group", "Días del grupo";
        Week: "Weeks of the group", "Semanas del grupo";
        Month: "Months of the group", "Meses del grupo";
    }
    own_rows[RowUnit]: label {
        Record: "Your rows", "Tus filas";
        Day: "Your days", "Tus días";
        Week: "Your weeks", "Tus semanas";
        Month: "Your months", "Tus meses";
    }
}

/// Says how many periods a comparison has.
pub fn over(language: Language, unit: PeriodUnit, count: usize) -> String {
    match unit {
        PeriodUnit::Month => over_months(language, count),
        PeriodUnit::Quarter => over_quarters(language, count),
        PeriodUnit::Year => over_years(language, count),
    }
}

/// The words of a result in a file.
pub fn file_words(language: Language, row: RowUnit) -> ResultWords {
    ResultWords {
        period: column_period(language).to_owned(),
        measure: measure(language).to_owned(),
        unit: unit(language).to_owned(),
        organizations: column_organizations(language).to_owned(),
        rows: group_rows(language, row).to_owned(),
        all_rows: all(language, row).to_owned(),
        by_organization: group(language).to_owned(),
        deviation: deviation(language).to_owned(),
        own: own_average(language).to_owned(),
        difference: difference(language).to_owned(),
        own_rows: own_rows(language, row).to_owned(),
    }
}
