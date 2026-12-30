//! Texts of the record of what left this computer.

use super::texts;

texts! {
    none: line "No number has left this computer.", "Ningún número ha salido de esta computadora.";
    left(moment): line
        "Your protected numbers left on {moment}",
        "Tus números protegidos salieron el {moment}";
    left_on(day): label "Left on {day}", "Salieron el {day}";
    left_title: label "What left this computer", "Lo que salió de esta computadora";
    look: button "Look at the record", "Ver el registro";
    study: button "Look at the study", "Ver el estudio";
    approved: label "Approved", "Aprobado";
    counts: label "Which parts have enough data", "Qué partes tienen suficientes datos";
    values: line
        "Your numbers in the parts with enough organizations",
        "Tus números en las partes con suficientes organizaciones";
    again(what): line "{what}, for the second time", "{what}, por segunda vez";
    numbers #(): label "1 number", "{count} numbers"; "1 número", "{count} números";
    protected_line: line
        "These are your numbers before their protection, and each one left protected.",
        "Estos son tus números antes de protegerlos, y cada uno salió protegido.";
    protected: detail
        "These are your numbers before their protection. Before each one left, the app added random numbers to it that can be removed only from the total of the group. So the server can read that total, and not your number.\nThe quantities are larger than the tables, because parts without your data leave as zeros, and one more number for each part says if you have data in it.",
        "Estos son tus números antes de protegerlos. Antes de que cada uno saliera, la aplicación le sumó números al azar que solo se pueden quitar del total del grupo. Así el servidor puede leer ese total, y no tu número.\nLas cantidades son mayores que las tablas, porque las partes sin datos tuyos salen como ceros, y un número más por cada parte dice si tienes datos en ella.";
    no_parts: line
        "Only that you do not have enough data in any part.",
        "Solo que no tienes suficientes datos en ninguna parte.";
    file_name(title): given "What left, {title}", "Lo que salió, {title}";
}
