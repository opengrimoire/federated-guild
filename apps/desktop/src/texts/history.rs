//! Texts of the record of what left this computer.

use super::texts;

texts! {
    none: "No number has left this computer.", "Ningún número ha salido de esta computadora.";
    left(moment): "Left on {moment}", "Salió el {moment}";
    left_title: "What left this computer", "Lo que salió de esta computadora";
    look: "Look at the record", "Ver el registro";
    study: "Look at the study", "Ver el estudio";
    purpose: "Purpose", "Para qué";
    approved: "Approved", "Aprobado";
    counts: "If there is enough data in each part", "Si hay suficientes datos en cada parte";
    values:
        "Your numbers in the parts with enough organizations",
        "Tus números en las partes con suficientes organizaciones";
    again(what): "{what}, for the second time", "{what}, por segunda vez";
    numbers #(): "1 number", "{count} numbers"; "1 número", "{count} números";
    protected:
        "These are your numbers before their protection. Each one left hidden with random numbers, so the server can only read the total of the group. The quantities are larger than the tables, because parts without your data leave as zeros, and one more number for each part says if you have data in it.",
        "Estos son tus números antes de protegerlos. Cada uno salió oculto con números al azar, así que el servidor solo puede leer el total del grupo. Las cantidades son mayores que las tablas, porque las partes sin datos tuyos salen como ceros, y un número más por cada parte dice si tienes datos en ella.";
    no_parts:
        "Only that you do not have enough data in any part.",
        "Solo que no tienes suficientes datos en ninguna parte.";
    file_name(title): "What left, {title}", "Lo que salió, {title}";
}
