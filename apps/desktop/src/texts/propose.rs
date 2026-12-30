//! Texts of the page where the administrator proposes a study.

use guild_app::{Flaw, Template};
use guild_study::{Combine, PeriodUnit, RowUnit};

use super::faults::{future, stop, too_recent};
use super::{Detail, Language, texts};
use crate::format::count;
use crate::propose::Step;

/// The texts that a template puts into the form.
pub struct Start {
    /// The question.
    pub title: &'static str,
    /// Why the group wants it.
    pub purpose: &'static str,
    /// The name of the number.
    pub label: &'static str,
    /// What the number means exactly.
    pub meaning: &'static str,
    /// The unit of the number.
    pub unit: &'static str,
    /// The name of the categories.
    pub category: &'static str,
}

texts! {
    templates[Template]: label {
        Income: "Income of each day", "Ingresos de cada día";
        Spend: "Average spend", "Gasto promedio";
        Occupancy: "Occupancy", "Ocupación";
        Days: "Days until an answer", "Días hasta una respuesta";
        Own: "Another number", "Otro número";
    }

    title: button "Propose a study", "Proponer un estudio";
    steps[Step]: label {
        Template: "Template", "Plantilla";
        Question: "Question", "Pregunta";
        Parts: "Parts", "Partes";
        Rules: "Rules", "Reglas";
    }
    next_step[Step]: button {
        Template: "Next: template", "Siguiente: plantilla";
        Question: "Next: question", "Siguiente: pregunta";
        Parts: "Next: parts", "Siguiente: partes";
        Rules: "Next: rules", "Siguiente: reglas";
    }
    back_to[Step]: button {
        Template: "Back to the templates", "Volver a las plantillas";
        Question: "Back to the question", "Volver a la pregunta";
        Parts: "Back to the parts", "Volver a las partes";
        Rules: "Back to the rules", "Volver a las reglas";
    }
    problems #(): line
        "1 problem to solve", "{count} problems to solve";
        "1 problema por resolver", "{count} problemas por resolver";
    problems_in #(step): line
        "1 problem to solve in “{step}”",
        "{count} problems to solve, the first one in “{step}”";
        "1 problema por resolver en “{step}”",
        "{count} problemas por resolver, el primero en “{step}”";

    question: label "Question", "Pregunta";
    purpose: label "What it is for", "Para qué sirve";
    numbers: title "Number to compare", "Número para comparar";
    label: label "Name", "Nombre";
    meaning: label "What it means exactly", "Qué significa exactamente";
    meaning_note: help
        "Everybody connects a column with this meaning, so say what counts and what does not.",
        "Cada quien conecta una columna con este significado, así que di qué cuenta y qué no cuenta.";
    unit: label "Unit", "Unidad";
    decimals: label "Decimals", "Decimales";
    min: label "Lowest accepted", "Mínimo aceptado";
    max: label "Highest accepted", "Máximo aceptado";
    bounds_note: help
        "Numbers outside these limits are left out, after the organization confirms it.",
        "Los números fuera de estos límites se dejan fuera, después de que la organización lo confirma.";
    commercial: label "Is it a price, a sale or a cost?", "¿Es un precio, una venta o un costo?";
    yes: label "Yes", "Sí";
    no: label "No", "No";
    commercial_note: help
        "If it is, the study only has numbers from at least 3 months ago, because recent ones between competitors can break the law.",
        "Si lo es, el estudio solo tiene números de hace al menos 3 meses, porque los recientes entre competidores pueden violar la ley.";
    row: label "One number for each", "Un número por cada";
    rows[RowUnit]: label {
        Record: "Row of the file", "Fila del archivo";
        Day: "Day", "Día";
        Week: "Week", "Semana";
        Month: "Month", "Mes";
    }
    days_together: label "Several rows of the same day", "Varias filas del mismo día";
    weeks_together: label "Several rows of the same week", "Varias filas de la misma semana";
    months_together: label "Several rows of the same month", "Varias filas del mismo mes";
    combines[Combine]: label {
        Sum: "Add them", "Sumarlas";
        Mean: "Average them", "Promediarlas";
    }
    add_number: button "Add a number", "Agregar un número";
    new_number: label "Another number", "Otro número";
    remove(name): title "Remove {name}", "Quitar {name}";
    categories: label "Categories", "Categorías";
    category: label "Name", "Nombre";
    levels: label "Options, one in each line", "Opciones, una en cada línea";
    levels_note: help
        "Each organization says which of its words belong to each option.",
        "Cada organización dice cuáles de sus palabras corresponden a cada opción.";
    add_category: button "Add a category", "Agregar una categoría";
    time: title "Periods", "Periodos";
    unit_of_time: label "Compare each", "Comparar cada";
    units[PeriodUnit]: label {
        Month: "Month", "Mes";
        Quarter: "Quarter", "Trimestre";
        Year: "Year", "Año";
    }
    first: label "From", "Desde";
    last: label "Until", "Hasta";
    group: label "Organizations to start", "Organizaciones para empezar";
    group_note(members): line "The group has {members}.", "El grupo tiene {members}.";
    decision: label "Days to decide", "Días para decidir";
    exchange: title
        "Hours that a computer can be off",
        "Horas que una computadora puede estar apagada";
    exchange_note: help
        "After this time the study goes on without that organization.",
        "Después de este tiempo el estudio sigue sin esa organización.";
    summary: label "The study", "El estudio";
    asked: label "Numbers", "Números";
    options #(name): line
        "{name}, 1 option", "{name}, {count} options";
        "{name}, 1 opción", "{name}, {count} opciones";
    propose: button "Propose to the group", "Proponer al grupo";

    empty: line "Write something here.", "Escribe algo aquí.";
    bad_text: line
        "This text is too long, or has letters that nobody can see.",
        "Este texto es demasiado largo, o tiene letras que nadie puede ver.";
    duplicate: line "Another one has the same name.", "Otro tiene el mismo nombre.";
    wrong_order: line "The end is before the start.", "El final está antes del inicio.";
    wrong_bounds: line
        "The highest number needs to be larger than the lowest one.",
        "El máximo tiene que ser mayor que el mínimo.";
    unfit: line "The app cannot propose this study.", "La aplicación no puede proponer este estudio.";
    too_large: line
        "The study has too many parts, so take fewer periods, options or numbers.",
        "El estudio tiene demasiadas partes, así que usa menos periodos, opciones o números.";
    no_number: line "Write a whole number.", "Escribe un número entero.";
    outside(min, max): line "Write a number from {min} to {max}.", "Escribe un número de {min} a {max}.";
    small_group(members, min): line
        "The group has {members} organizations, and a study needs at least {min}.",
        "El grupo tiene {members} organizaciones, y un estudio necesita al menos {min}.";
    same_category(name): line "“{name}” is there twice.", "“{name}” está dos veces.";
    bad_category(name): line
        "“{name}” is too long, or has letters that nobody can see.",
        "“{name}” es demasiado largo, o tiene letras que nadie puede ver.";
    category_count(min, max): line
        "Write from {min} to {max} options.",
        "Escribe de {min} a {max} opciones.";

    outcome: label "What leaves and what comes back", "Lo que sale y lo que regresa";
    sends: label "Each organization sends, protected", "Cada organización envía, protegido";
    has: label "If it has enough data", "Si tiene datos suficientes";
    sent_rows[RowUnit]: label {
        Record: "How many rows it has", "Cuántas filas tiene";
        Day: "How many days it has", "Cuántos días tiene";
        Week: "How many weeks it has", "Cuántas semanas tiene";
        Month: "How many months it has", "Cuántos meses tiene";
    }
    sent_average: title
        "Its average, and the square of that average",
        "Su promedio, y el cuadrado de ese promedio";
    gets: label "Everybody gets", "Todos reciben";
    group_average: label "The average of the organizations", "El promedio de las organizaciones";
    spread: label "How different the organizations are", "Qué tan distintas son las organizaciones";
    organizations: label "How many organizations there are", "Cuántas organizaciones hay";
    total_rows[RowUnit]: label {
        Record: "How many rows they have in total", "Cuántas filas tienen en total";
        Day: "How many days they have in total", "Cuántos días tienen en total";
        Week: "How many weeks they have in total", "Cuántas semanas tienen en total";
        Month: "How many months they have in total", "Cuántos meses tienen en total";
    }
    each_month #(): line
        "This for each month, option and number: 1 part.",
        "This for each month, option and number: {count} parts.";
        "Esto para cada mes, opción y número: 1 parte.",
        "Esto para cada mes, opción y número: {count} partes.";
    each_quarter #(): line
        "This for each quarter, option and number: 1 part.",
        "This for each quarter, option and number: {count} parts.";
        "Esto para cada trimestre, opción y número: 1 parte.",
        "Esto para cada trimestre, opción y número: {count} partes.";
    each_year #(): line
        "This for each year, option and number: 1 part.",
        "This for each year, option and number: {count} parts.";
        "Esto para cada año, opción y número: 1 parte.",
        "Esto para cada año, opción y número: {count} partes.";
    hidden(min): line
        "A part with fewer than {min} organizations stays hidden.",
        "Una parte con menos de {min} organizaciones queda oculta.";
    small(group): line
        "With {group} organizations, many parts of the result can stay hidden.",
        "Con {group} organizaciones, muchas partes del resultado pueden quedar ocultas.";
}

/// The question about several rows of the same time. A row alone has none.
pub fn together(language: Language, row: RowUnit) -> Option<&'static str> {
    match row {
        RowUnit::Record => None,
        RowUnit::Day => Some(days_together(language)),
        RowUnit::Week => Some(weeks_together(language)),
        RowUnit::Month => Some(months_together(language)),
    }
}

/// Says how many parts a study has.
pub fn each(language: Language, unit: PeriodUnit, parts: usize) -> String {
    match unit {
        PeriodUnit::Month => each_month(language, parts),
        PeriodUnit::Quarter => each_quarter(language, parts),
        PeriodUnit::Year => each_year(language, parts),
    }
}

/// Says a problem of a draft.
pub fn flaw(language: Language, flaw: Flaw) -> Detail {
    let text: Detail = match flaw {
        Flaw::Text => bad_text(language).into(),
        Flaw::Duplicate => duplicate(language).into(),
        Flaw::Count { .. } | Flaw::TooLarge => too_large(language).into(),
        Flaw::Order => wrong_order(language).into(),
        Flaw::Bounds => wrong_bounds(language).into(),
        Flaw::Range { min, max } => return outside(language, count(min), count(max)).into(),
        Flaw::Future => future(language).into(),
        Flaw::TooRecent => too_recent(language),
        Flaw::Unsafe { reason } => stop(language, reason),
        Flaw::Other => unfit(language).into(),
    };
    text
}

/// The texts of a template in the form. Another number starts empty.
pub fn start(language: Language, template: Template) -> Option<Start> {
    Some(match (template, language) {
        (Template::Income, Language::En) => Start {
            title: "How much do we sell on a normal day?",
            purpose: "To know if a month was good or bad for everybody, or only for one organization.",
            label: "Income of the day",
            meaning: "Everything sold in one day, with taxes and without cancelled sales.",
            unit: "USD",
            category: "Sector",
        },
        (Template::Income, Language::Es) => Start {
            title: "¿Cuánto vendemos en un día normal?",
            purpose: "Para saber si un mes fue bueno o malo para todos, o solo para una organización.",
            label: "Ingresos del día",
            meaning: "Todo lo vendido en un día, con impuestos y sin ventas canceladas.",
            unit: "MXN",
            category: "Sector",
        },
        (Template::Spend, Language::En) => Start {
            title: "How much does a customer spend?",
            purpose: "To know if customers spend more or less than in similar places.",
            label: "Spend of a customer",
            meaning: "The total of one sale, with taxes and without cancelled sales.",
            unit: "USD",
            category: "Department",
        },
        (Template::Spend, Language::Es) => Start {
            title: "¿Cuánto gasta un cliente?",
            purpose: "Para saber si los clientes gastan más o menos que en lugares parecidos.",
            label: "Gasto de un cliente",
            meaning: "El total de una venta, con impuestos y sin ventas canceladas.",
            unit: "MXN",
            category: "Departamento",
        },
        (Template::Occupancy, Language::En) => Start {
            title: "How full are we?",
            purpose: "To know if a month was slow for everybody, or only for one organization.",
            label: "Occupancy",
            meaning: "Rooms used in one day, for each 100 that could be used.",
            unit: "%",
            category: "Type of room",
        },
        (Template::Occupancy, Language::Es) => Start {
            title: "¿Qué tan llenos estamos?",
            purpose: "Para saber si un mes fue flojo para todos, o solo para una organización.",
            label: "Ocupación",
            meaning: "Habitaciones usadas en un día, por cada 100 que se podían usar.",
            unit: "%",
            category: "Tipo de habitación",
        },
        (Template::Days, Language::En) => Start {
            title: "How long do people wait for an answer?",
            purpose: "To know which requests take longer here than in similar offices.",
            label: "Days until the answer",
            meaning: "Days from the request until its answer, with weekends.",
            unit: "days",
            category: "Type of request",
        },
        (Template::Days, Language::Es) => Start {
            title: "¿Cuánto espera la gente por una respuesta?",
            purpose: "Para saber qué trámites tardan más aquí que en oficinas parecidas.",
            label: "Días hasta la respuesta",
            meaning: "Días desde la solicitud hasta su respuesta, con fines de semana.",
            unit: "días",
            category: "Tipo de trámite",
        },
        (Template::Own, _) => return None,
    })
}
