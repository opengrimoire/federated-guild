//! Texts of the settings.

use guild_app::{KeyPlace, Theme};

use super::texts;

texts! {
    general: "General", "General";
    about: "About", "Acerca de";
    theme: "Theme", "Tema";
    app_theme: "App theme", "Tema de la aplicación";
    themes[Theme]: {
        System: "As the system", "Como el sistema";
        Light: "Light", "Claro";
        Dark: "Dark", "Oscuro";
    }
    zoom: "Zoom", "Zoom";
    app_zoom: "App zoom", "Zoom de la aplicación";
    text: "Text", "Texto";
    text_size: "Text size", "Tamaño del texto";
    text_size_help: "Changes only the text, not the rest of the app", "Cambia solo el texto, no el resto de la aplicación";
    motion: "Motion", "Movimiento";
    smooth: "Smooth scrolling", "Desplazamiento suave";
    smooth_help: "Without it, the page jumps to its new place", "Sin él, la página salta a su nuevo lugar";
    language: "Language", "Idioma";
    app_language: "App language", "Idioma de la aplicación";
    as_system: "As the system", "Como el sistema";
    notifications: "Notifications", "Notificaciones";
    notify: "Tell me about my studies", "Avisarme de mis estudios";
    notify_help:
        "When a study needs your decision or has a result. The notification never names the study.",
        "Cuando un estudio necesita tu decisión o tiene un resultado. La notificación nunca dice el nombre del estudio.";
    shortcut: "Shortcut:", "Atajo:";
    shortcuts: "Shortcuts:", "Atajos:";
    main_key: "Ctrl", "Ctrl";
    shift_key: "Shift", "Mayús";
    reset: "Reset", "Restablecer";
    folder: "Folder", "Carpeta";
    place: "Where the data is", "Dónde están los datos";
    data: "Data", "Datos";
    key: "Key of the data", "Clave de los datos";
    keys[KeyPlace]: {
        Keyring: "In the keyring of the system", "En el llavero del sistema";
        File: "In a file of the same folder", "En un archivo de la misma carpeta";
    }
    version: "Version", "Versión";
    license: "License", "Licencia";
    licenses: "Licenses of its parts", "Licencias de sus partes";
    choose_part: "Choose a part", "Elige una parte";
    part: "Part", "Parte";
    address: "Address", "Dirección";
    no_text:
        "The package has no license text. The name of its license says which one it is.",
        "El paquete no trae el texto de la licencia. El nombre de la licencia dice cuál es.";
    not_saved:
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
