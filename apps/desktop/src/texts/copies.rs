//! Texts of the copies of the data.

use super::texts;

texts! {
    title: title "Copy", "Copia";
    never: line
        "Without a copy, your place in the group and your results are only on this computer.",
        "Sin una copia, tu lugar en el grupo y tus resultados están solo en esta computadora.";
    old #(day): line
        "Your last copy, of {day}, does not have your last study.",
        "Your last copy, of {day}, does not have your last {count} studies.";
        "Tu última copia, del {day}, no tiene tu último estudio.",
        "Tu última copia, del {day}, no tiene tus últimos {count} estudios.";
    last(day): label "Last copy: {day}", "Última copia: {day}";
    make: button "Make a copy", "Hacer una copia";
    key_title: label "Key of the copy", "Clave de la copia";
    key_note: line
        "Nobody can open the copy without this key, and the app does not show it again.",
        "Nadie puede abrir la copia sin esta clave, y la aplicación no la muestra otra vez.";
    key_apart: line "Keep it apart from the file.", "Guárdala aparte del archivo.";
    not_copied: line
        "You did not copy the key, and without it nobody can open this copy.",
        "No copiaste la clave, y sin ella nadie puede abrir esta copia.";
    keep: button "I have the key", "Ya tengo la clave";
    go_on: title "Go on from a copy", "Continuar desde una copia";
    go_on_with: line "You need the copy and its key.", "Necesitas la copia y su clave.";
    choose: button "Choose the file of the copy", "Elegir el archivo de la copia";
    restore: button "Go on from this copy", "Continuar desde esta copia";
}

/// The name of a new copy. Names with a day that sorts stay in the order of time.
pub fn file_name(day: &str) -> String {
    format!("Federated Guild {day}.guildcopy")
}
