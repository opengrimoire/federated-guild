//! Texts of the copies of the data.

use super::texts;

texts! {
    title: title "Copy", "Copia";
    never: detail
        "Your place in the group and your results are only on this computer. With a copy you can go on from another one.",
        "Tu lugar en el grupo y tus resultados están solo en esta computadora. Con una copia puedes continuar desde otra.";
    old #(day): detail
        "Your last copy is of {day}. It does not have your last study.",
        "Your last copy is of {day}. It does not have your last {count} studies.";
        "Tu última copia es del {day}. No tiene tu último estudio.",
        "Tu última copia es del {day}. No tiene tus últimos {count} estudios.";
    last(day): label "Last copy: {day}", "Última copia: {day}";
    make: button "Make a copy", "Hacer una copia";
    key_title: label "Key of the copy", "Clave de la copia";
    key_note: detail
        "Nobody can open the copy without this key, and the app does not show it again. Keep it apart from the file.",
        "Nadie puede abrir la copia sin esta clave, y la aplicación no la muestra otra vez. Guárdala aparte del archivo.";
    not_copied: detail
        "You did not copy the key. Without it, nobody can open this copy.",
        "No copiaste la clave. Sin ella, nadie puede abrir esta copia.";
    keep: button "I have the key", "Ya tengo la clave";
    go_on: title "Go on from a copy", "Continuar desde una copia";
    choose: button "Choose the file of the copy", "Elegir el archivo de la copia";
    restore: button "Go on from this copy", "Continuar desde esta copia";
}

/// The name of a new copy. Names with a day that sorts stay in the order of time.
pub fn file_name(day: &str) -> String {
    format!("Federated Guild {day}.guildcopy")
}
