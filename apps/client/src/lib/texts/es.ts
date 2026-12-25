import type { Texts } from "./en";

/** Spanish texts of the interface, for a reader in Mexico. */
export const es: Texts = {
  name: "Federated Guild",
  tryAgain: "Intentar de nuevo",
  areas: {
    label: "Áreas",
    menu: "Menú",
    menuWith: (undecided) => `Menú, ${undecided}`,
    studies: "Estudios",
    groups: "Grupos",
    settings: "Configuración",
    undecided: (count) => `${count} por decidir`,
  },
  desk: {
    loading: "Abriendo tus grupos y estudios",
    slow: "Si el sistema pide la contraseña del llavero, escríbela ahí.",
    answered: (moment) => `Última respuesta: ${moment}`,
    of: (group, problem) => `${group}: ${problem}`,
  },
  studies: {
    none: "Todavía no hay estudios.",
    decide: "Tu decisión",
    current: "En curso",
    ended: "Terminados",
    proposed: (moment) => `Tienes hasta el ${moment} para decidir`,
    proposedIn: (moment, distance) => `Tienes hasta el ${moment} para decidir (${distance})`,
    missed: (day) => `El tiempo para decidir terminó el ${day}`,
    declined: "No participas",
    open: (ready, invited) => `${ready} de ${invited} organizaciones están listas`,
    openUnknown: "Espera a las organizaciones",
    approved: (ready, invited) => `Aprobaste. ${ready} de ${invited} organizaciones están listas`,
    approvedUnknown: "Aprobaste",
    left_out: "El estudio empezó sin tu organización",
    elsewhere:
      "Tu organización participó desde otra computadora, o antes de recuperar esta con una copia. Esta computadora no tiene el registro",
    running: "Las computadoras están trabajando en él. Deja la aplicación abierta",
    stopped: "Tu organización dejó de participar",
    done: (count) => `Resultado con ${count} organizaciones`,
    doneUnknown: "El resultado está aquí",
    finished: "Las organizaciones tienen el resultado",
    failed: "No hay resultado",
    expired: "El resultado ya no está disponible. Tu computadora estuvo apagada demasiado tiempo",
  },
  stops: {
    person: "Tú lo detuviste.",
    few_members_differ:
      "El grupo es casi el mismo que en un estudio anterior. La diferencia entre los dos resultados podría mostrar los números de unas pocas organizaciones.",
    combination:
      "Junto con resultados anteriores, este podría mostrar los números de unas pocas organizaciones.",
    other_division:
      "Un estudio anterior tiene los mismos datos con otras categorías o periodos. Los dos juntos podrían mostrar una parte que estaba oculta.",
    other_numbers: "Un estudio anterior usó otra columna u otra unidad para los mismos datos.",
    missing_record:
      "Tu organización participó en un estudio sobre los mismos meses, y esta computadora no tiene el registro. Por eso no puede revisar si los dos resultados juntos muestran tus números.",
    contradiction: "Los números del grupo se contradicen, así que tu computadora no continuó.",
  },
  failures: {
    withdrawn: "Quien administra el grupo lo retiró.",
    not_started: "Quien administra el grupo no lo inició a tiempo.",
    too_few_approvals: "Muy pocas organizaciones lo aprobaron.",
    too_few_members: "Demasiadas computadoras estaban apagadas.",
    refused: "Demasiadas organizaciones dejaron de participar, por ejemplo por un estudio anterior.",
    nothing_visible: "Ninguna parte del resultado tiene suficientes organizaciones.",
    damaged: "Una organización envió algo que dañó el total.",
  },
  faults: {
    already_open:
      "La aplicación ya está abierta, u otro programa usa su carpeta. Ciérralo e intenta de nuevo.",
    folder:
      "La aplicación no puede usar su carpeta. Revisa si el disco está lleno y si tu cuenta puede escribir ahí.",
    keyring:
      "La aplicación guarda la clave de tus datos en el llavero del sistema, y el llavero no respondió. Desbloquéalo e intenta de nuevo.",
    key_missing:
      "Tus datos están en esta computadora, pero su clave no está en el llavero del sistema. La aplicación no cambió nada. Si tienes una copia, puedes continuar con ella.",
    wrong_key:
      "La clave no abre los datos de esta computadora. La aplicación no cambió nada. Si tienes una copia, puedes continuar con ella.",
    storage: "La aplicación no pudo leer o escribir sus datos en esta computadora.",
    not_a_copy: "Este archivo no es una copia de Federated Guild, o está dañado.",
    wrong_copy_key: "Esta clave no abre la copia. Revisa que esté completa y que sea la de este archivo.",
    has_groups: "Esta computadora ya tiene un grupo, así que no puede continuar desde una copia.",
    file_access:
      "La aplicación no pudo leer o escribir este archivo. Revisa que el archivo siga ahí, que haya espacio en el disco y que otro programa no lo esté usando.",
    unknown_analysis: "Esta versión de la aplicación no puede hacer este tipo de estudio.",
    unreachable: "El servidor no responde. Revisa tu conexión a internet e intenta de nuevo.",
    untrusted:
      "La aplicación no puede confirmar que este es el servidor correcto. No continúes y avisa a quien administra el grupo.",
    setup: "La aplicación no pudo preparar sus conexiones. Si usa un certificado propio, revisa ese archivo.",
    bad_answer: "El servidor envió algo que no corresponde. La aplicación no lo usó.",
    refused: "El servidor no acepta a tu organización en este grupo. Pregunta a quien administra el grupo.",
    unknown_to_server: "El servidor ya no conoce este grupo o estudio. Pregunta a quien administra el grupo.",
    unknown_invitation: "El servidor no conoce esta invitación. Pide una nueva.",
    changed: "Algo cambió mientras tanto. Revísalo de nuevo.",
    busy: "El servidor tiene demasiado trabajo ahora. Intenta de nuevo en un minuto.",
    server_full: "El servidor no tiene lugar para más. Avisa a quien lo opera.",
    server_fault: "El servidor tiene una falla. Avisa a quien lo opera.",
    damaged_invitation: "La invitación no está completa. Copia todo el texto otra vez.",
    bad_address: "Esta no es la dirección de un servidor. Un ejemplo es https://guild.example.",
    bad_name: "Escribe un nombre de 120 caracteres como máximo.",
    too_recent:
      "Los precios, ventas y costos deben tener al menos 3 meses, porque los números recientes entre competidores pueden violar la ley.",
    future: "El estudio tiene un periodo que no ha terminado.",
    unfit_study: "El estudio no está completo o es demasiado grande.",
    unfit_data: "Los números del archivo no corresponden al estudio.",
    unknown: "Este grupo o estudio ya no está en esta computadora.",
    not_administrator: "Solo quien administra el grupo puede hacer esto.",
    full_group: "El grupo no tiene lugar para otra organización.",
  },
  files: {
    too_large:
      "El archivo es demasiado grande. Guarda solo los meses del estudio en otro archivo y elige ese.",
    not_a_table: "La aplicación no encontró una tabla en este archivo.",
    locked: "El archivo tiene contraseña. Guárdalo sin ella y vuelve a elegirlo.",
    damaged: "La aplicación no puede leer este archivo. Ábrelo en Excel, guárdalo otra vez y elige el nuevo.",
    wrong_encoding: "Las letras de este archivo no corresponden a esta opción. Elige otra.",
    empty: "El archivo está vacío.",
  },
  otherFormats: {
    binary_excel:
      "La aplicación no lee este formato antiguo de Excel. Guarda el archivo como .xlsx y elige ese.",
    open_document: "La aplicación no lee este formato. Guarda el archivo como .xlsx o CSV y elige ese.",
    web_page:
      "Este archivo es una página web, aunque su nombre diga Excel. Ábrelo en Excel, guárdalo como .xlsx y elige ese.",
    pdf: "Este archivo es un PDF. La aplicación necesita la misma tabla en Excel o CSV.",
  },
  openQuote: (line) =>
    `Unas comillas en la línea ${line} no se cierran. Corrígelas en el archivo y vuelve a elegirlo.`,
  passing: {
    unreachable: "El servidor no responde. La aplicación lo sigue intentando.",
    busy: "El servidor tiene demasiado trabajo ahora. La aplicación lo sigue intentando.",
  },
  tooFew: (found, required) => `${found} organizaciones están listas, y el estudio necesita ${required}.`,
  otherFault: "La aplicación tiene una falla. Ciérrala y ábrela de nuevo.",
  groups: {
    none: "Esta computadora todavía no está en ningún grupo.",
    administers: "Tú lo administras",
    waiting: "Quien administra el grupo todavía no agrega a tu organización",
    organizations: "Organizaciones",
    invited: "Invitadas",
    server: "Servidor",
  },
  settings: {
    theme: "Tema",
    themes: { system: "Como el sistema", light: "Claro", dark: "Oscuro" },
    language: "Idioma",
    languages: { en: "English", es: "Español" },
    data: "Datos",
    key: "Clave de los datos",
    keys: { keyring: "En el llavero del sistema", file: "En un archivo de la misma carpeta" },
    version: "Versión",
    troubles: {
      read: "La aplicación no pudo leer tus preferencias, así que sigue las del sistema.",
      save: "La aplicación no pudo guardar esta elección. Funciona hasta que cierres la aplicación.",
    },
  },
};
