//! What happened, what to do and the cause, for each fault of the core.

use gpui::SharedString;
use guild_app::Fault;
use guild_data::{OtherFormat, ReadError};
use guild_member::Stop;
use guild_protocol::limits;

use super::{Detail, Language, texts};
use crate::format::count;

/// An address that shows the form of all addresses.
const EXAMPLE: &str = "https://guild.example";

/// What the app says about a fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    /// What happened, in one line.
    pub happened: SharedString,
    /// What the person can do, what the app does, or the reason of a stop, in one line.
    pub to_do: Option<SharedString>,
    /// Why it happened, for the people who want to know.
    pub cause: Option<Detail>,
}

impl Said {
    /// A fault that has only what happened.
    fn only(happened: impl Into<SharedString>) -> Self {
        Self {
            happened: happened.into(),
            to_do: None,
            cause: None,
        }
    }

    /// Adds what the person can do.
    fn so(mut self, to_do: impl Into<SharedString>) -> Self {
        self.to_do = Some(to_do.into());
        self
    }

    /// Adds the cause.
    fn because(mut self, cause: impl Into<Detail>) -> Self {
        self.cause = Some(cause.into());
        self
    }

    /// The two lines as one text, for a place that has one line.
    pub fn lines(&self) -> SharedString {
        match &self.to_do {
            Some(to_do) => format!("{} {to_do}", self.happened).into(),
            None => self.happened.clone(),
        }
    }

    /// Adds why the app stops here: the reason in one line, and the whole one as the cause.
    fn stopped(self, language: Language, reason: Stop) -> Self {
        Self {
            cause: more(language, reason),
            ..self.so(stop_line(language, reason))
        }
    }
}

/// The whole reason of a stop, when it says more than its line.
fn more(language: Language, reason: Stop) -> Option<Detail> {
    let whole = stop(language, reason);
    (whole != Detail::new(stop_line(language, reason))).then_some(whole)
}

impl From<&'static str> for Said {
    fn from(line: &'static str) -> Self {
        Self::only(line)
    }
}

impl From<String> for Said {
    fn from(line: String) -> Self {
        Self::only(line)
    }
}

impl From<SharedString> for Said {
    fn from(line: SharedString) -> Self {
        Self::only(line)
    }
}

/// Says that commercial numbers are too recent, and why that matters.
pub fn too_recent(language: Language) -> Said {
    Said::only(old_enough(language)).because(old_enough_why(language))
}

/// Says why a study is not safe beside the earlier ones.
pub fn not_safe(language: Language, reason: Stop) -> Said {
    Said {
        cause: more(language, reason),
        ..Said::only(stop_line(language, reason))
    }
}

texts! {
    stop[Stop]: detail {
        Person: "You stopped it.", "Tú lo detuviste.";
        FewMembersDiffer:
            "The group is almost the same as in an earlier study. The difference between both results could show the numbers of a few organizations.",
            "El grupo es casi el mismo que en un estudio anterior. La diferencia entre los dos resultados podría mostrar los números de unas pocas organizaciones.";
        Combination:
            "Together with earlier results, this one could show the numbers of a few organizations.",
            "Junto con resultados anteriores, este podría mostrar los números de unas pocas organizaciones.";
        OtherDivision:
            "An earlier study divides the same data in another way, such as other categories, periods or minimums. Both together could show a part that was hidden.",
            "Un estudio anterior divide los mismos datos de otra forma, como otras categorías, otros periodos u otros mínimos. Los dos juntos podrían mostrar una parte que estaba oculta.";
        OtherNumbers:
            "An earlier study used another column, another unit or other limits for the same data.",
            "Un estudio anterior usó otra columna, otra unidad u otros límites para los mismos datos.";
        MissingRecord:
            "Your organization took part in a study about the same months, and this computer has no record of it. So it cannot check if both results together show your numbers.",
            "Tu organización participó en un estudio sobre los mismos meses, y esta computadora no tiene el registro. Por eso no puede revisar si los dos resultados juntos muestran tus números.";
        Contradiction:
            "The numbers of the group contradict each other, so your computer did not continue.",
            "Los números del grupo se contradicen, así que tu computadora no continuó.";
    }
    stop_line[Stop]: line {
        Person: "You stopped it.", "Tú lo detuviste.";
        FewMembersDiffer:
            "Together, this result and an earlier one could show the numbers of a few organizations.",
            "Juntos, este resultado y uno anterior podrían mostrar los números de pocas organizaciones.";
        Combination:
            "Together with earlier results, this one could show the numbers of a few organizations.",
            "Junto con resultados anteriores, este podría mostrar los números de unas pocas organizaciones.";
        OtherDivision:
            "Together, this result and an earlier one could show a part that was hidden.",
            "Juntos, este resultado y uno anterior podrían mostrar una parte que estaba oculta.";
        OtherNumbers:
            "An earlier study used another column, another unit or other limits for the same data.",
            "Un estudio anterior usó otra columna, otra unidad u otros límites para los mismos datos.";
        MissingRecord:
            "This computer cannot check if this result and an earlier one together show your numbers.",
            "Esta computadora no puede revisar si este resultado y uno anterior, juntos, muestran tus números.";
        Contradiction:
            "The numbers of the group contradict each other, so your computer did not continue.",
            "Los números del grupo se contradicen, así que tu computadora no continuó.";
    }
    future: line
        "The study has a period that has not ended.",
        "El estudio tiene un periodo que no ha terminado.";

    why: label "Why", "Por qué";
    broken_title: title "The app has a fault", "La aplicación tiene una falla";
    already_open_title: title "The app or its folder is in use", "La aplicación o su carpeta está en uso";
    folder_title: title
        "The app cannot use its folder",
        "La aplicación no puede usar su carpeta";
    keyring_title: title "The keyring did not answer", "El llavero no respondió";
    key_missing_title: title "The key of your data is missing", "Falta la clave de tus datos";
    wrong_key_title: title "The key does not open your data", "La clave no abre tus datos";
    storage_title: title
        "The app cannot use its data",
        "La aplicación no puede usar sus datos";
    damaged_data_title: title "The data of the app is damaged", "Los datos de la aplicación están dañados";
    other_version_title: title
        "A newer version wrote your data",
        "Una versión más nueva escribió tus datos";
    setup_title: title
        "The app cannot prepare its connections",
        "La aplicación no puede preparar sus conexiones";
    not_open: title "The app could not open your data", "La aplicación no pudo abrir tus datos";

    broken: line "The app has a fault.", "La aplicación tiene una falla.";
    broken_do: line "Close it and open it again.", "Ciérrala y ábrela de nuevo.";
    already_open: line
        "The app is already open.",
        "La aplicación ya está abierta.";
    already_open_do: line
        "Close the app or the program that uses its folder, and try again.",
        "Cierra la aplicación o el programa que usa su carpeta e intenta de nuevo.";
    already_open_why: detail
        "If you do not see it, another program uses its folder.",
        "Si no la ves, otro programa usa su carpeta.";
    folder: line "The app cannot use its folder.", "La aplicación no puede usar su carpeta.";
    folder_do: line
        "Look if the disk is full and if your account can write there.",
        "Revisa si el disco está lleno y si tu cuenta puede escribir ahí.";
    keyring: line
        "The keyring of the system did not answer.",
        "El llavero del sistema no respondió.";
    keyring_do: line "Unlock it and try again.", "Desbloquéalo e intenta de nuevo.";
    keyring_why: detail
        "The app keeps the key of your data in the keyring of the system.",
        "La aplicación guarda la clave de tus datos en el llavero del sistema.";
    key_missing: line
        "The key of your data is not in the keyring of the system.",
        "La clave de tus datos no está en el llavero del sistema.";
    from_copy: line
        "If you have a copy, you can go on from it.",
        "Si tienes una copia, puedes continuar con ella.";
    key_missing_why: detail
        "Your data is on this computer. The app changed nothing.",
        "Tus datos están en esta computadora. La aplicación no cambió nada.";
    wrong_key: line
        "The key does not open the data on this computer.",
        "La clave no abre los datos de esta computadora.";
    changed_nothing: detail "The app changed nothing.", "La aplicación no cambió nada.";
    storage: line
        "The app could not read or write its data on this computer.",
        "La aplicación no pudo leer o escribir sus datos en esta computadora.";
    damaged_data: line
        "The data of the app on this computer is damaged.",
        "Los datos de la aplicación en esta computadora están dañados.";
    other_version: line
        "A newer version of the app wrote the data on this computer.",
        "Una versión más nueva de la aplicación escribió los datos de esta computadora.";
    other_version_do: line "Install that version again.", "Instala otra vez esa versión.";
    not_a_copy: line
        "This file is not a copy of Federated Guild, or it is damaged.",
        "Este archivo no es una copia de Federated Guild, o está dañado.";
    wrong_copy_key: line "This key does not open the copy.", "Esta clave no abre la copia.";
    wrong_copy_key_do: line
        "Look if it is complete and if it belongs to this file.",
        "Revisa que esté completa y que sea la de este archivo.";
    has_groups: line
        "This computer already has a group, so it cannot go on from a copy.",
        "Esta computadora ya tiene un grupo, así que no puede continuar desde una copia.";
    file_access: line
        "The app could not read or write this file.",
        "La aplicación no pudo leer o escribir este archivo.";
    file_access_do: line
        "Look if the file is still there, if the disk is full and if another program uses it.",
        "Revisa que el archivo siga ahí, que el disco tenga espacio y que otro programa no lo use.";
    unknown_analysis: line
        "This version of the app cannot do this kind of study.",
        "Esta versión de la aplicación no puede hacer este tipo de estudio.";
    unreachable: line "The server does not answer.", "El servidor no responde.";
    unreachable_do: line
        "Look at your internet connection and try again.",
        "Revisa tu conexión a internet e intenta de nuevo.";
    keeps_trying: line "The app keeps trying.", "La aplicación lo sigue intentando.";
    untrusted: line
        "The app cannot confirm that this is the right server.",
        "La aplicación no puede confirmar que este es el servidor correcto.";
    untrusted_do: line
        "Do not continue, and tell the administrator.",
        "No continúes y avisa a quien administra el grupo.";
    setup: line
        "The app could not prepare its connections.",
        "La aplicación no pudo preparar sus conexiones.";
    setup_do: line
        "If it uses its own certificate, look at that file.",
        "Si usa un certificado propio, revisa ese archivo.";
    bad_answer: line
        "The server sent something that does not fit.",
        "El servidor envió algo que no corresponde.";
    not_used: detail "The app did not use it.", "La aplicación no lo usó.";
    refused: line
        "The server does not accept your organization in this group.",
        "El servidor no acepta a tu organización en este grupo.";
    ask_administrator: line "Ask the administrator.", "Pregunta a quien administra el grupo.";
    unknown_to_server: line
        "The server does not know this group or study any more.",
        "El servidor ya no conoce este grupo o estudio.";
    unknown_invitation: line
        "The server does not know this invitation.",
        "El servidor no conoce esta invitación.";
    unknown_invitation_do: line "Ask for a new one.", "Pide una nueva.";
    changed: line "Something changed in the meantime.", "Algo cambió mientras tanto.";
    changed_do: line "Look at it again.", "Revísalo de nuevo.";
    busy: line
        "The server has too much work now.",
        "El servidor tiene demasiado trabajo ahora.";
    busy_do: line "Try again in a minute.", "Intenta de nuevo en un minuto.";
    server_full: line "The server has no place for more.", "El servidor no tiene lugar para más.";
    tell_operator: line "Tell the person who operates it.", "Avisa a quien lo opera.";
    server_fault: line "The server has a fault.", "El servidor tiene una falla.";
    damaged_invitation: line "The invitation is not complete.", "La invitación no está completa.";
    damaged_invitation_do: line "Copy the whole text again.", "Copia todo el texto otra vez.";
    bad_address: line
        "This is not the address of a server.",
        "Esta no es la dirección de un servidor.";
    bad_address_do(example): line "An example is {example}.", "Un ejemplo es {example}.";
    bad_name: line
        "The app cannot use this name.",
        "La aplicación no puede usar este nombre.";
    bad_name_do(longest): line
        "Write a name of at most {longest} characters that no other organization of the group has.",
        "Escribe un nombre de {longest} caracteres como máximo que no tenga otra organización del grupo.";
    old_enough: line
        "Prices, sales and costs need to be at least 3 months old.",
        "Los precios, ventas y costos deben tener al menos 3 meses.";
    old_enough_why: detail
        "Recent numbers between competitors can break the law.",
        "Los números recientes entre competidores pueden violar la ley.";
    unfit_study: line
        "The study is not complete or is too large.",
        "El estudio no está completo o es demasiado grande.";
    unfit_data: line
        "The numbers of the file do not fit the study.",
        "Los números del archivo no corresponden al estudio.";
    changed_sources: line
        "The app cannot approve this study.",
        "La aplicación no puede aprobar este estudio.";
    unsafe_group: line
        "The app cannot continue with this study.",
        "La aplicación no puede continuar con este estudio.";
    unknown: line
        "This group or study is not on this computer any more.",
        "Este grupo o estudio ya no está en esta computadora.";
    not_administrator: line
        "Only the administrator of the group can do this.",
        "Solo quien administra el grupo puede hacer esto.";
    full_group: line
        "The group has no place for another organization.",
        "El grupo no tiene lugar para otra organización.";
    too_few(found, required): line
        "{found} organizations are ready, and the study needs {required}.",
        "{found} organizaciones están listas, y el estudio necesita {required}.";

    too_large: line "The file is too large.", "El archivo es demasiado grande.";
    too_large_do: line
        "Save only the months of the study in another file and choose that one.",
        "Guarda solo los meses del estudio en otro archivo y elige ese.";
    not_a_table: line
        "The app found no table in this file.",
        "La aplicación no encontró una tabla en este archivo.";
    other_format[OtherFormat]: line {
        BinaryExcel:
            "The app does not read this older format of Excel.",
            "La aplicación no lee este formato antiguo de Excel.";
        OpenDocument: "The app does not read this format.", "La aplicación no lee este formato.";
        WebPage:
            "This file is a web page, also when its name says Excel.",
            "Este archivo es una página web, aunque su nombre diga Excel.";
        Pdf: "This file is a PDF.", "Este archivo es un PDF.";
    }
    other_format_do[OtherFormat]: line {
        BinaryExcel:
            "Save the file as .xlsx and choose that one.",
            "Guarda el archivo como .xlsx y elige ese.";
        OpenDocument:
            "Save the file as .xlsx or CSV and choose that one.",
            "Guarda el archivo como .xlsx o CSV y elige ese.";
        WebPage:
            "Open it in Excel, save it as .xlsx and choose that one.",
            "Ábrelo en Excel, guárdalo como .xlsx y elige ese.";
        Pdf:
            "The app needs the same table as Excel or CSV.",
            "La aplicación necesita la misma tabla en Excel o CSV.";
    }
    locked: line "The file has a password.", "El archivo tiene contraseña.";
    locked_do: line
        "Save it without one and choose it again.",
        "Guárdalo sin ella y vuelve a elegirlo.";
    damaged: line
        "The app cannot read this file.",
        "La aplicación no puede leer este archivo.";
    damaged_do: line
        "Open it in Excel, save it again and choose the new one.",
        "Ábrelo en Excel, guárdalo otra vez y elige el nuevo.";
    wrong_encoding: line
        "The letters of this file do not fit this choice.",
        "Las letras de este archivo no corresponden a esta opción.";
    wrong_encoding_do: line "Choose another one.", "Elige otra.";
    open_quote(line): line
        "A quotation mark in line {line} has no end.",
        "Unas comillas en la línea {line} no se cierran.";
    open_quote_do: line
        "Correct it in the file and choose it again.",
        "Corrígelas en el archivo y vuelve a elegirlo.";
    empty: line "The file is empty.", "El archivo está vacío.";
}

/// Names a fault that stops the start of the app, for the head of its page.
pub fn title(language: Language, fault: &Fault) -> &'static str {
    let title = match fault {
        Fault::Broken => broken_title,
        Fault::AlreadyOpen => already_open_title,
        Fault::Folder => folder_title,
        Fault::Keyring => keyring_title,
        Fault::KeyMissing => key_missing_title,
        Fault::WrongKey => wrong_key_title,
        Fault::Storage => storage_title,
        Fault::DamagedData => damaged_data_title,
        Fault::OtherVersion => other_version_title,
        Fault::Setup => setup_title,
        _ => not_open,
    };
    title(language)
}

/// Says a fault after something that the person asked for.
pub fn fault(language: Language, fault: &Fault) -> Said {
    let l = language;
    match fault {
        Fault::Broken => Said::only(broken(l)).so(broken_do(l)),
        Fault::AlreadyOpen => Said::only(already_open(l)).so(already_open_do(l)).because(already_open_why(l)),
        Fault::Folder => Said::only(self::folder(l)).so(folder_do(l)),
        Fault::Keyring => Said::only(keyring(l))
            .so(keyring_do(l))
            .because(keyring_why(l)),
        Fault::KeyMissing => Said::only(key_missing(l))
            .so(from_copy(l))
            .because(key_missing_why(l)),
        Fault::WrongKey => Said::only(wrong_key(l))
            .so(from_copy(l))
            .because(changed_nothing(l)),
        Fault::Storage => Said::only(storage(l)).so(folder_do(l)),
        Fault::DamagedData => Said::only(damaged_data(l)).so(from_copy(l)),
        Fault::OtherVersion => Said::only(other_version(l)).so(other_version_do(l)),
        Fault::NotACopy => Said::only(not_a_copy(l)),
        Fault::WrongCopyKey => Said::only(wrong_copy_key(l)).so(wrong_copy_key_do(l)),
        Fault::HasGroups => Said::only(has_groups(l)),
        Fault::FileAccess => Said::only(file_access(l)).so(file_access_do(l)),
        Fault::File { reason } => read_error(l, reason),
        Fault::UnknownAnalysis => Said::only(unknown_analysis(l)),
        Fault::Unreachable => Said::only(unreachable(l)).so(unreachable_do(l)),
        Fault::Untrusted => Said::only(untrusted(l)).so(untrusted_do(l)),
        Fault::Setup => Said::only(setup(l)).so(setup_do(l)),
        Fault::BadAnswer => Said::only(bad_answer(l)).because(not_used(l)),
        Fault::Refused => Said::only(refused(l)).so(ask_administrator(l)),
        Fault::UnknownToServer => Said::only(unknown_to_server(l)).so(ask_administrator(l)),
        Fault::UnknownInvitation => Said::only(unknown_invitation(l)).so(unknown_invitation_do(l)),
        Fault::Changed => Said::only(changed(l)).so(changed_do(l)),
        Fault::Busy => Said::only(busy(l)).so(busy_do(l)),
        Fault::ServerFull => Said::only(server_full(l)).so(tell_operator(l)),
        Fault::ServerFault => Said::only(server_fault(l)).so(tell_operator(l)),
        Fault::DamagedInvitation => Said::only(damaged_invitation(l)).so(damaged_invitation_do(l)),
        Fault::BadAddress => Said::only(bad_address(l)).so(bad_address_do(l, EXAMPLE)),
        Fault::BadName => Said::only(bad_name(l)).so(bad_name_do(l, count(limits::NAME))),
        Fault::TooRecent => too_recent(l),
        Fault::Future => Said::only(future(l)),
        Fault::UnfitStudy => Said::only(unfit_study(l)),
        Fault::UnfitData => Said::only(unfit_data(l)),
        Fault::ChangedSources { reason } => Said::only(changed_sources(l)).stopped(l, *reason),
        Fault::UnsafeGroup { reason } => Said::only(unsafe_group(l)).stopped(l, *reason),
        Fault::Unknown => Said::only(unknown(l)),
        Fault::NotAdministrator => Said::only(not_administrator(l)),
        Fault::FullGroup => Said::only(full_group(l)),
        Fault::TooFew { found, required } => {
            Said::only(too_few(l, count(found), count(required)))
        }
    }
}

/// Says why a file cannot be read.
fn read_error(language: Language, reason: &ReadError) -> Said {
    let l = language;
    match reason {
        ReadError::TooLarge => Said::only(too_large(l)).so(too_large_do(l)),
        ReadError::NotATable => Said::only(not_a_table(l)),
        ReadError::Unsupported { format } => {
            Said::only(other_format(l, *format)).so(other_format_do(l, *format))
        }
        ReadError::Locked => Said::only(locked(l)).so(locked_do(l)),
        ReadError::Damaged => Said::only(damaged(l)).so(damaged_do(l)),
        ReadError::WrongEncoding => Said::only(wrong_encoding(l)).so(wrong_encoding_do(l)),
        ReadError::OpenQuote { line } => Said::only(open_quote(l, count(line))).so(open_quote_do(l)),
        ReadError::Empty => Said::only(empty(l)),
    }
}

/// Tells whether the problem ends without the person, because the app keeps trying.
pub fn is_passing(fault: &Fault) -> bool {
    matches!(fault, Fault::Unreachable | Fault::Busy)
}

/// Says a problem that the app met while it works alone, where the person did not ask for anything.
pub fn trouble(language: Language, trouble: &Fault) -> Said {
    match trouble {
        Fault::Unreachable => Said::only(unreachable(language)).so(keeps_trying(language)),
        Fault::Busy => Said::only(busy(language)).so(keeps_trying(language)),
        _ => fault(language, trouble),
    }
}
