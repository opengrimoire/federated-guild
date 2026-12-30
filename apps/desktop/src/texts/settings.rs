//! Texts of the settings.

use guild_app::{KeyPlace, Theme};

use super::texts;

texts! {
    general: label "General", "General";
    about: label "About", "Acerca de";
    theme: button "Theme", "Tema";
    app_theme: label "App theme", "Tema de la aplicación";
    themes[Theme]: label {
        System: "As the system", "Como el sistema";
        Light: "Light", "Claro";
        Dark: "Dark", "Oscuro";
    }
    zoom: title "Zoom", "Zoom";
    app_zoom: label "App zoom", "Zoom de la aplicación";
    text: title "Text", "Texto";
    text_size: label "Text size", "Tamaño del texto";
    text_size_help: line "Changes only the text, not the rest of the app", "Cambia solo el texto, no el resto de la aplicación";
    motion: title "Motion", "Movimiento";
    smooth: label "Smooth scrolling", "Desplazamiento suave";
    smooth_help: line "Without it, the page jumps to its new place", "Sin él, la página salta a su nuevo lugar";
    language: title "Language", "Idioma";
    app_language: label "App language", "Idioma de la aplicación";
    as_system: label "As the system", "Como el sistema";
    notifications: title "Notifications", "Notificaciones";
    notify: label "Tell me about my studies", "Avisarme de mis estudios";
    notify_help: detail
        "When a study needs your decision or has a result. The notification never names the study.",
        "Cuando un estudio necesita tu decisión o tiene un resultado. La notificación nunca dice el nombre del estudio.";
    shortcut: label "Shortcut:", "Atajo:";
    shortcuts: label "Shortcuts:", "Atajos:";
    main_key: label "Ctrl", "Ctrl";
    shift_key: label "Shift", "Mayús";
    reset: button "Reset", "Restablecer";
    folder: label "Folder", "Carpeta";
    place: title "Where the data is", "Dónde están los datos";
    data: label "Data", "Datos";
    key: label "Key of the data", "Clave de los datos";
    keys[KeyPlace]: label {
        Keyring: "In the keyring of the system", "En el llavero del sistema";
        File: "In a file of the same folder", "En un archivo de la misma carpeta";
    }
    version: label "Version", "Versión";
    license: label "License", "Licencia";
    licenses: title "Licenses of its parts", "Licencias de sus partes";
    choose_part: label "Choose a part", "Elige una parte";
    part: label "Part", "Parte";
    address: label "Address", "Dirección";
    no_text: detail
        "The package has no license text. The name of its license says which one it is.",
        "El paquete no trae el texto de la licencia. El nombre de la licencia dice cuál es.";
    not_saved: detail
        "The app could not save this choice. It works until you close the app.",
        "La aplicación no pudo guardar esta elección. Funciona hasta que cierres la aplicación.";
}

/// The name of a language, in that language.
pub fn language_name(language: super::Language) -> &'static str {
    match language {
        super::Language::En => "English",
        super::Language::Es => "Español",
    }
}

/// The license of the project.
pub const LICENSE: &str = "Apache 2.0";
