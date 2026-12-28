//! Texts of the window and of the controls that every screen uses.

use super::texts;

texts! {
    try_again: "Try again", "Intentar de nuevo";
    back: "Back", "Volver";
    done: "Done", "Listo";
    loading: "Loading", "Cargando";

    areas: "Areas", "Áreas";
    menu: "Menu", "Menú";
    menu_with(undecided): "Menu, {undecided}", "Menú, {undecided}";
    studies: "Studies", "Estudios";
    groups: "Groups", "Grupos";
    history: "History", "Historial";
    settings: "Settings", "Configuración";
    undecided(count): "{count} to decide", "{count} por decidir";

    minimize: "Minimize", "Minimizar";
    maximize: "Maximize", "Maximizar";
    restore: "Restore", "Restaurar";
    help: "Explanation", "Explicación";
    escape_key: "Esc", "Esc";
    enter_key: "Enter", "Entrar";

    opening: "Opening your groups and studies", "Abriendo tus grupos y estudios";
    slow_keyring:
        "If the system asks for the password of the keyring, write it there.",
        "Si el sistema pide la contraseña del llavero, escríbela ahí.";
    last_answer(moment): "Last answer: {moment}", "Última respuesta: {moment}";
    problem_of(group, problem): "{group}: {problem}", "{group}: {problem}";

    search: "Search", "Buscar";
    nothing_found: "Nothing found", "Sin resultados";
    copy: "Copy", "Copiar";
    copied: "Copied", "Copiado";
    save_table: "Save as CSV", "Guardar como CSV";
    saved: "Saved.", "Guardado.";

    closing_title: "A study needs this computer", "Un estudio necesita esta computadora";
    closing_why:
        "Your organization is in a study that has not ended. If the app is closed, your computer does not answer, and your numbers can stay out of the result.",
        "Tu organización está en un estudio que no ha terminado. Si la aplicación está cerrada, tu computadora no responde y tus números pueden quedar fuera del resultado.";
    close: "Close", "Cerrar";
    keep_open: "Keep it open in the background", "Dejarla abierta en segundo plano";
}
