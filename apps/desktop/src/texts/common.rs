//! Texts of the window and of the controls that every screen uses.

use super::texts;

texts! {
    try_again: button "Try again", "Intentar de nuevo";
    back: button "Back", "Volver";
    done: button "Done", "Listo";
    loading: button "Loading", "Cargando";

    areas: label "Areas", "Áreas";
    studies: label "Studies", "Estudios";
    groups: label "Groups", "Grupos";
    history: label "History", "Historial";
    settings: button "Settings", "Configuración";
    undecided(count): label "{count} to decide", "{count} por decidir";

    minimize: button "Minimize", "Minimizar";
    maximize: button "Maximize", "Maximizar";
    restore: button "Restore", "Restaurar";
    enter_key: label "Enter", "Entrar";

    opening: label "Opening your groups and studies", "Abriendo tus grupos y estudios";
    slow_keyring: line
        "If the system asks for the password of the keyring, write it there.",
        "Si el sistema pide la contraseña del llavero, escríbela ahí.";
    last_answer(moment): given "Last answer: {moment}", "Última respuesta: {moment}";
    problem_of(group, problem): given "{group}: {problem}", "{group}: {problem}";

    search: label "Search", "Buscar";
    nothing_found: label "Nothing found", "Sin resultados";
    copy: button "Copy", "Copiar";
    copied: button "Copied", "Copiado";
    help: label "Help", "Ayuda";
    step_done: label "Done", "Listo";
    step_of(at, count, name): label "Step {at} of {count}: {name}", "Paso {at} de {count}: {name}";
    save_table: button "Save as CSV", "Guardar como CSV";
    saved: line "Saved.", "Guardado.";

    closing_title: title "A study needs this computer", "Un estudio necesita esta computadora";
    closing_why: detail
        "Your organization is in a study that has not ended. If the app is closed, your computer does not answer, and your numbers can stay out of the result.",
        "Tu organización está en un estudio que no ha terminado. Si la aplicación está cerrada, tu computadora no responde y tus números pueden quedar fuera del resultado.";
    close: button "Close", "Cerrar";
    keep_open: button "Keep it open in the background", "Dejarla abierta en segundo plano";
}
