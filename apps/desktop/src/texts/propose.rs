//! Texts of the page where the administrator proposes a study.

use guild_app::{Flaw, Template};
use guild_study::{Combine, PeriodUnit, RowUnit};

use super::faults::{future, stop, too_recent};
use super::{Language, texts};
use crate::format::count;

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
    templates[Template]: {
        Income: "Income of each day", "Ingresos de cada día";
        Spend: "Average spend", "Gasto promedio";
        Occupancy: "Occupancy", "Ocupación";
        Days: "Days until an answer", "Días hasta una respuesta";
        Own: "Another number", "Otro número";
    }

    title: "Propose a study", "Proponer un estudio";
    question: "Question", "Pregunta";
    purpose: "What the answer is for", "Para qué sirve la respuesta";
    numbers: "Number to compare", "Número para comparar";
    label: "Name", "Nombre";
    meaning: "What it means exactly", "Qué significa exactamente";
    meaning_note:
        "Everybody connects a column with this meaning, so say what counts and what does not.",
        "Cada quien conecta una columna con este significado, así que di qué cuenta y qué no cuenta.";
    unit: "Unit", "Unidad";
    decimals: "Decimals", "Decimales";
    min: "Lowest accepted", "Mínimo aceptado";
    max: "Highest accepted", "Máximo aceptado";
    bounds_note:
        "Numbers outside these limits are left out, after the organization confirms it.",
        "Los números fuera de estos límites se dejan fuera, después de que la organización lo confirma.";
    commercial: "Is it a price, a sale or a cost?", "¿Es un precio, una venta o un costo?";
    yes: "Yes", "Sí";
    no: "No", "No";
    commercial_note:
        "Then the study only has numbers from at least 3 months ago, because recent ones between competitors can break the law.",
        "Entonces el estudio solo tiene números de hace al menos 3 meses, porque los recientes entre competidores pueden violar la ley.";
    row: "One number for each", "Un número por cada";
    rows[RowUnit]: {
        Record: "Row of the file", "Fila del archivo";
        Day: "Day", "Día";
        Week: "Week", "Semana";
        Month: "Month", "Mes";
    }
    days_together: "Several rows of the same day", "Varias filas del mismo día";
    weeks_together: "Several rows of the same week", "Varias filas de la misma semana";
    months_together: "Several rows of the same month", "Varias filas del mismo mes";
    combines[Combine]: {
        Sum: "Add them", "Sumarlas";
        Mean: "Average them", "Promediarlas";
    }
    add_number: "Add a number", "Agregar un número";
    new_number: "Another number", "Otro número";
    remove(name): "Remove {name}", "Quitar {name}";
    categories: "Categories", "Categorías";
    category: "Name", "Nombre";
    levels: "Options", "Opciones";
    levels_note:
        "One in each line. Each organization says which of its words belong to each option.",
        "Una en cada línea. Cada organización dice cuáles de sus palabras corresponden a cada opción.";
    add_category: "Add a category", "Agregar una categoría";
    time: "Months", "Meses";
    unit_of_time: "Compare each", "Comparar cada";
    units[PeriodUnit]: {
        Month: "Month", "Mes";
        Quarter: "Quarter", "Trimestre";
        Year: "Year", "Año";
    }
    first: "From", "Desde";
    last: "Until", "Hasta";
    participation: "Participation", "Participación";
    group: "Organizations that it needs to start", "Organizaciones que necesita para empezar";
    group_note(members): "The group has {members}.", "El grupo tiene {members}.";
    decision: "Days to decide", "Días para decidir";
    exchange:
        "Hours that a computer can be off",
        "Horas que una computadora puede estar apagada";
    exchange_note:
        "After this time the study goes on without that organization.",
        "Después de este tiempo el estudio sigue sin esa organización.";
    propose: "Propose to the group", "Proponer al grupo";

    empty: "Write something here.", "Escribe algo aquí.";
    bad_text:
        "This text is too long, or has letters that nobody can see.",
        "Este texto es demasiado largo, o tiene letras que nadie puede ver.";
    duplicate: "Another one has the same name.", "Otro tiene el mismo nombre.";
    wrong_order: "The end is before the start.", "El final está antes del inicio.";
    wrong_bounds:
        "The highest number needs to be larger than the lowest one.",
        "El máximo tiene que ser mayor que el mínimo.";
    unfit: "The app cannot propose this study.", "La aplicación no puede proponer este estudio.";
    too_large:
        "The study has too many parts. Take fewer months, options or numbers.",
        "El estudio tiene demasiadas partes. Usa menos meses, opciones o números.";
    no_number: "Write a whole number.", "Escribe un número entero.";
    outside(min, max): "Write a number from {min} to {max}.", "Escribe un número de {min} a {max}.";
    small_group(members, min):
        "The group has {members} organizations, and a study needs at least {min}.",
        "El grupo tiene {members} organizaciones, y un estudio necesita al menos {min}.";
    same_category(name): "“{name}” is there twice.", "“{name}” está dos veces.";
    bad_category(name):
        "“{name}” is too long, or has letters that nobody can see.",
        "“{name}” es demasiado largo, o tiene letras que nadie puede ver.";
    category_count(min, max):
        "Write from {min} to {max} options.",
        "Escribe de {min} a {max} opciones.";

    outcome: "What leaves and what comes back", "Lo que sale y lo que regresa";
    sends: "Each organization sends, protected", "Cada organización envía, protegido";
    has: "If it has enough data", "Si tiene datos suficientes";
    sent_rows[RowUnit]: {
        Record: "How many rows it has", "Cuántas filas tiene";
        Day: "How many days it has", "Cuántos días tiene";
        Week: "How many weeks it has", "Cuántas semanas tiene";
        Month: "How many months it has", "Cuántos meses tiene";
    }
    sent_average:
        "Its average, and the square of that average",
        "Su promedio, y el cuadrado de ese promedio";
    gets: "Everybody gets", "Todos reciben";
    group_average: "The average of the organizations", "El promedio de las organizaciones";
    spread: "How different the organizations are", "Qué tan distintas son las organizaciones";
    organizations: "How many organizations there are", "Cuántas organizaciones hay";
    total_rows[RowUnit]: {
        Record: "How many rows they have in total", "Cuántas filas tienen en total";
        Day: "How many days they have in total", "Cuántos días tienen en total";
        Week: "How many weeks they have in total", "Cuántas semanas tienen en total";
        Month: "How many months they have in total", "Cuántos meses tienen en total";
    }
    each_month #():
        "This for each month, option and number: 1 part.",
        "This for each month, option and number: {count} parts.";
        "Esto para cada mes, opción y número: 1 parte.",
        "Esto para cada mes, opción y número: {count} partes.";
    each_quarter #():
        "This for each quarter, option and number: 1 part.",
        "This for each quarter, option and number: {count} parts.";
        "Esto para cada trimestre, opción y número: 1 parte.",
        "Esto para cada trimestre, opción y número: {count} partes.";
    each_year #():
        "This for each year, option and number: 1 part.",
        "This for each year, option and number: {count} parts.";
        "Esto para cada año, opción y número: 1 parte.",
        "Esto para cada año, opción y número: {count} partes.";
    hidden(min):
        "A part with fewer than {min} organizations stays hidden.",
        "Una parte con menos de {min} organizaciones queda oculta.";
    small(group):
        "With {group} organizations, many parts of the result can stay hidden. A larger group shows more of them.",
        "Con {group} organizaciones, muchas partes del resultado pueden quedar ocultas. Un grupo más grande muestra más.";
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
pub fn flaw(language: Language, flaw: Flaw) -> String {
    let text = match flaw {
        Flaw::Text => bad_text(language),
        Flaw::Duplicate => duplicate(language),
        Flaw::Count { .. } | Flaw::TooLarge => too_large(language),
        Flaw::Order => wrong_order(language),
        Flaw::Bounds => wrong_bounds(language),
        Flaw::Range { min, max } => return outside(language, count(min), count(max)),
        Flaw::Future => future(language),
        Flaw::TooRecent => too_recent(language),
        Flaw::Unsafe { reason } => stop(language, reason),
        Flaw::Other => unfit(language),
    };
    text.to_owned()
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
