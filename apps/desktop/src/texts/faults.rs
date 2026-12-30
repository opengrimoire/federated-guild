//! What happened, what still works and what to do, for each fault of the core.

use guild_app::Fault;
use guild_data::{OtherFormat, ReadError};
use guild_member::Stop;
use guild_protocol::limits;

use super::{Detail, Language, texts};
use crate::format::count;

/// An address that shows the form of all addresses.
const EXAMPLE: &str = "https://guild.example";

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
    other_format[OtherFormat]: detail {
        BinaryExcel:
            "The app does not read this older format of Excel. Save the file as .xlsx and choose that one.",
            "La aplicación no lee este formato antiguo de Excel. Guarda el archivo como .xlsx y elige ese.";
        OpenDocument:
            "The app does not read this format. Save the file as .xlsx or CSV and choose that one.",
            "La aplicación no lee este formato. Guarda el archivo como .xlsx o CSV y elige ese.";
        WebPage:
            "This file is a web page, also when its name says Excel. Open it in Excel, save it as .xlsx and choose that one.",
            "Este archivo es una página web, aunque su nombre diga Excel. Ábrelo en Excel, guárdalo como .xlsx y elige ese.";
        Pdf:
            "This file is a PDF. The app needs the same table as Excel or CSV.",
            "Este archivo es un PDF. La aplicación necesita la misma tabla en Excel o CSV.";
    }
    open_quote(line): detail
        "A quotation mark in line {line} has no end. Correct it in the file and choose it again.",
        "Unas comillas en la línea {line} no se cierran. Corrígelas en el archivo y vuelve a elegirlo.";
    too_few(found, required): line
        "{found} organizations are ready, and the study needs {required}.",
        "{found} organizaciones están listas, y el estudio necesita {required}.";
    bad_name(longest): line
        "Write a name of at most {longest} characters that no other organization of the group has.",
        "Escribe un nombre de {longest} caracteres como máximo que no tenga otra organización del grupo.";
    bad_address(example): detail
        "This is not the address of a server. An example is {example}.",
        "Esta no es la dirección de un servidor. Un ejemplo es {example}.";
    too_recent: detail
        "Prices, sales and costs need to be at least 3 months old, because recent numbers between competitors can break the law.",
        "Los precios, ventas y costos deben tener al menos 3 meses, porque los números recientes entre competidores pueden violar la ley.";
    future: line
        "The study has a period that has not ended.",
        "El estudio tiene un periodo que no ha terminado.";
    unreachable_yet: detail
        "The server does not answer. The app keeps trying.",
        "El servidor no responde. La aplicación lo sigue intentando.";
    busy_yet: detail
        "The server has too much work now. The app keeps trying.",
        "El servidor tiene demasiado trabajo ahora. La aplicación lo sigue intentando.";
}

/// Says a fault after something that the person asked for.
pub fn fault(language: Language, fault: &Fault) -> Detail {
    let [en, es] = match fault {
        Fault::Broken => [
            "The app has a fault. Close it and open it again.",
            "La aplicación tiene una falla. Ciérrala y ábrela de nuevo.",
        ],
        Fault::AlreadyOpen => [
            "The app is already open, or another program uses its folder. Close it and try again.",
            "La aplicación ya está abierta, u otro programa usa su carpeta. Ciérralo e intenta de nuevo.",
        ],
        Fault::Folder => [
            "The app cannot use its folder. Look if the disk is full and if your account can write there.",
            "La aplicación no puede usar su carpeta. Revisa si el disco está lleno y si tu cuenta puede escribir ahí.",
        ],
        Fault::Keyring => [
            "The app keeps the key of your data in the keyring of the system, and the keyring did not answer. Unlock it and try again.",
            "La aplicación guarda la clave de tus datos en el llavero del sistema, y el llavero no respondió. Desbloquéalo e intenta de nuevo.",
        ],
        Fault::KeyMissing => [
            "Your data is on this computer, but its key is not in the keyring of the system. The app changed nothing. If you have a copy, you can go on from it.",
            "Tus datos están en esta computadora, pero su clave no está en el llavero del sistema. La aplicación no cambió nada. Si tienes una copia, puedes continuar con ella.",
        ],
        Fault::WrongKey => [
            "The key does not open the data on this computer. The app changed nothing. If you have a copy, you can go on from it.",
            "La clave no abre los datos de esta computadora. La aplicación no cambió nada. Si tienes una copia, puedes continuar con ella.",
        ],
        Fault::Storage => [
            "The app could not read or write its data on this computer.",
            "La aplicación no pudo leer o escribir sus datos en esta computadora.",
        ],
        Fault::DamagedData => [
            "The data of the app on this computer is damaged. If you have a copy, you can go on from it.",
            "Los datos de la aplicación en esta computadora están dañados. Si tienes una copia, puedes continuar con ella.",
        ],
        Fault::OtherVersion => [
            "A newer version of the app wrote the data on this computer. Install that version again.",
            "Una versión más nueva de la aplicación escribió los datos de esta computadora. Instala otra vez esa versión.",
        ],
        Fault::NotACopy => [
            "This file is not a copy of Federated Guild, or it is damaged.",
            "Este archivo no es una copia de Federated Guild, o está dañado.",
        ],
        Fault::WrongCopyKey => [
            "This key does not open the copy. Look if it is complete and if it belongs to this file.",
            "Esta clave no abre la copia. Revisa que esté completa y que sea la de este archivo.",
        ],
        Fault::HasGroups => [
            "This computer already has a group, so it cannot go on from a copy.",
            "Esta computadora ya tiene un grupo, así que no puede continuar desde una copia.",
        ],
        Fault::FileAccess => [
            "The app could not read or write this file. Look if the file is still there, if the disk is full and if another program uses it.",
            "La aplicación no pudo leer o escribir este archivo. Revisa que el archivo siga ahí, que haya espacio en el disco y que otro programa no lo esté usando.",
        ],
        Fault::File { reason } => return read_error(language, reason),
        Fault::UnknownAnalysis => [
            "This version of the app cannot do this kind of study.",
            "Esta versión de la aplicación no puede hacer este tipo de estudio.",
        ],
        Fault::Unreachable => [
            "The server does not answer. Look at your internet connection and try again.",
            "El servidor no responde. Revisa tu conexión a internet e intenta de nuevo.",
        ],
        Fault::Untrusted => [
            "The app cannot confirm that this is the right server. Do not continue, and tell the administrator.",
            "La aplicación no puede confirmar que este es el servidor correcto. No continúes y avisa a quien administra el grupo.",
        ],
        Fault::Setup => [
            "The app could not prepare its connections. If it uses its own certificate, look at that file.",
            "La aplicación no pudo preparar sus conexiones. Si usa un certificado propio, revisa ese archivo.",
        ],
        Fault::BadAnswer => [
            "The server sent something that does not fit. The app did not use it.",
            "El servidor envió algo que no corresponde. La aplicación no lo usó.",
        ],
        Fault::Refused => [
            "The server does not accept your organization in this group. Ask the administrator.",
            "El servidor no acepta a tu organización en este grupo. Pregunta a quien administra el grupo.",
        ],
        Fault::UnknownToServer => [
            "The server does not know this group or study any more. Ask the administrator.",
            "El servidor ya no conoce este grupo o estudio. Pregunta a quien administra el grupo.",
        ],
        Fault::UnknownInvitation => [
            "The server does not know this invitation. Ask for a new one.",
            "El servidor no conoce esta invitación. Pide una nueva.",
        ],
        Fault::Changed => [
            "Something changed in the meantime. Look at it again.",
            "Algo cambió mientras tanto. Revísalo de nuevo.",
        ],
        Fault::Busy => [
            "The server has too much work now. Try again in a minute.",
            "El servidor tiene demasiado trabajo ahora. Intenta de nuevo en un minuto.",
        ],
        Fault::ServerFull => [
            "The server has no place for more. Tell the person who operates it.",
            "El servidor no tiene lugar para más. Avisa a quien lo opera.",
        ],
        Fault::ServerFault => [
            "The server has a fault. Tell the person who operates it.",
            "El servidor tiene una falla. Avisa a quien lo opera.",
        ],
        Fault::DamagedInvitation => [
            "The invitation is not complete. Copy the whole text again.",
            "La invitación no está completa. Copia todo el texto otra vez.",
        ],
        Fault::BadAddress => return bad_address(language, EXAMPLE),
        Fault::BadName => return bad_name(language, count(limits::NAME)).into(),
        Fault::TooRecent => return too_recent(language),
        Fault::Future => return future(language).into(),
        Fault::UnfitStudy => [
            "The study is not complete or is too large.",
            "El estudio no está completo o es demasiado grande.",
        ],
        Fault::UnfitData => [
            "The numbers of the file do not fit the study.",
            "Los números del archivo no corresponden al estudio.",
        ],
        Fault::ChangedSources { reason } | Fault::UnsafeGroup { reason } => {
            return stop(language, *reason);
        }
        Fault::Unknown => [
            "This group or study is not on this computer any more.",
            "Este grupo o estudio ya no está en esta computadora.",
        ],
        Fault::NotAdministrator => [
            "Only the administrator of the group can do this.",
            "Solo quien administra el grupo puede hacer esto.",
        ],
        Fault::FullGroup => [
            "The group has no place for another organization.",
            "El grupo no tiene lugar para otra organización.",
        ],
        Fault::TooFew { found, required } => {
            return too_few(language, count(found), count(required)).into();
        }
    };
    match language {
        Language::En => en.into(),
        Language::Es => es.into(),
    }
}

/// Says why a file cannot be read.
fn read_error(language: Language, reason: &ReadError) -> Detail {
    let [en, es] = match reason {
        ReadError::TooLarge => [
            "The file is too large. Save only the months of the study in another file and choose that one.",
            "El archivo es demasiado grande. Guarda solo los meses del estudio en otro archivo y elige ese.",
        ],
        ReadError::NotATable => [
            "The app found no table in this file.",
            "La aplicación no encontró una tabla en este archivo.",
        ],
        ReadError::Unsupported { format } => return other_format(language, *format),
        ReadError::Locked => [
            "The file has a password. Save it without one and choose it again.",
            "El archivo tiene contraseña. Guárdalo sin ella y vuelve a elegirlo.",
        ],
        ReadError::Damaged => [
            "The app cannot read this file. Open it in Excel, save it again and choose the new one.",
            "La aplicación no puede leer este archivo. Ábrelo en Excel, guárdalo otra vez y elige el nuevo.",
        ],
        ReadError::WrongEncoding => [
            "The letters of this file do not fit this choice. Choose another one.",
            "Las letras de este archivo no corresponden a esta opción. Elige otra.",
        ],
        ReadError::OpenQuote { line } => return open_quote(language, count(line)),
        ReadError::Empty => ["The file is empty.", "El archivo está vacío."],
    };
    match language {
        Language::En => en.into(),
        Language::Es => es.into(),
    }
}

/// Tells whether the problem ends without the person, because the app keeps trying.
pub fn is_passing(fault: &Fault) -> bool {
    matches!(fault, Fault::Unreachable | Fault::Busy)
}

/// Says a problem that the app met while it works alone, where the person did not ask for anything.
pub fn trouble(language: Language, trouble: &Fault) -> Detail {
    match trouble {
        Fault::Unreachable => unreachable_yet(language),
        Fault::Busy => busy_yet(language),
        _ => fault(language, trouble),
    }
}
