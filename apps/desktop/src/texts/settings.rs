//! Texts of the settings.

use guild_app::{KeyPlace, Theme};

use super::texts;

texts! {
    theme: "Theme", "Tema";
    themes[Theme]: {
        System: "As the system", "Como el sistema";
        Light: "Light", "Claro";
        Dark: "Dark", "Oscuro";
    }
    language: "Language", "Idioma";
    data: "Data", "Datos";
    key: "Key of the data", "Clave de los datos";
    keys[KeyPlace]: {
        Keyring: "In the keyring of the system", "En el llavero del sistema";
        File: "In a file of the same folder", "En un archivo de la misma carpeta";
    }
    version: "Version", "Versión";
    license: "License", "Licencia";
    licenses: "Licenses of its parts", "Licencias de sus partes";
    not_read:
        "The app could not read your choices, so it follows the system.",
        "La aplicación no pudo leer tus preferencias, así que sigue las del sistema.";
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
