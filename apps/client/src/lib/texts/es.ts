import type { Texts } from "./en";
import { file } from "./file/es";
import { history } from "./history/es";
import { result } from "./result/es";
import { study } from "./study/es";

/** Spanish texts of the interface, for a reader in Mexico. */
export const es: Texts = {
  name: "Federated Guild",
  tryAgain: "Intentar de nuevo",
  back: "Volver",
  done: "Listo",
  loading: "Cargando",
  areas: {
    label: "Áreas",
    menu: "Menú",
    menuWith: (undecided) => `Menú, ${undecided}`,
    studies: "Estudios",
    groups: "Grupos",
    history: "Historial",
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
    none: "Todavía no hay estudios. Cuando quien administra tu grupo proponga uno, aparece aquí.",
    noneProposed: "Todavía no hay estudios. Puedes proponer uno a tu grupo.",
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
  wait: {
    start: (moment, required) =>
      `Empieza cuando todas estén listas. Si no, empieza el ${moment} con las que estén listas, si son ${required} o más.`,
    startAll: (moment) => `Empieza cuando todas estén listas. Si falta una el ${moment}, no hay resultado.`,
    all: "Todas están listas, así que empieza solo en cuanto la computadora de quien administra el grupo esté encendida.",
    late: "El plazo para aprobar terminó. El estudio empieza cuando la computadora de quien administra el grupo esté encendida.",
    counts: "Las computadoras cuentan cuántas organizaciones tienen datos en cada parte.",
    values: "Las computadoras suman los números protegidos.",
    again: "La primera vez no funcionó, así que lo hacen de nuevo.",
    end: (moment, distance) =>
      `Las computadoras apagadas tienen hasta el ${moment} para volver (${distance}).`,
    usual: "Si todas las computadoras están encendidas, por lo común termina en unos minutos.",
    background: "Puedes minimizar la ventana y usar la computadora para otras cosas.",
  },
  stops: {
    person: "Tú lo detuviste.",
    few_members_differ:
      "El grupo es casi el mismo que en un estudio anterior. La diferencia entre los dos resultados podría mostrar los números de unas pocas organizaciones.",
    combination:
      "Junto con resultados anteriores, este podría mostrar los números de unas pocas organizaciones.",
    other_division:
      "Un estudio anterior divide los mismos datos de otra forma, como otras categorías, otros periodos u otros mínimos. Los dos juntos podrían mostrar una parte que estaba oculta.",
    other_numbers: "Un estudio anterior usó otra columna, otra unidad u otros límites para los mismos datos.",
    missing_record:
      "Tu organización participó en un estudio sobre los mismos meses, y esta computadora no tiene el registro. Por eso no puede revisar si los dos resultados juntos muestran tus números.",
    contradiction: "Los números del grupo se contradicen, así que tu computadora no continuó.",
  },
  failures: {
    withdrawn: "Quien administra el grupo lo retiró.",
    not_started: "Quien administra el grupo no lo inició a tiempo.",
    too_few_approvals: "Muy pocas organizaciones lo aprobaron.",
    too_few_members: "Demasiadas computadoras estaban apagadas.",
    refused:
      "Demasiadas organizaciones dejaron de participar, por ejemplo porque un estudio anterior pidió los mismos datos. Otro estudio puede pedir otros meses u otros números.",
    nothing_visible: "Ninguna parte del resultado tiene suficientes organizaciones.",
    damaged: "Una organización envió algo que dañó el total.",
  },
  faults: {
    broken: "La aplicación tiene una falla. Ciérrala y ábrela de nuevo.",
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
    damaged_data:
      "Los datos de la aplicación en esta computadora están dañados. Si tienes una copia, puedes continuar con ella.",
    other_version:
      "Una versión más nueva de la aplicación escribió los datos de esta computadora. Instala otra vez esa versión.",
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
    administers: "Tú administras este grupo.",
    waiting:
      "Ya te uniste. La computadora de quien administra el grupo agrega a tu organización la próxima vez que su aplicación esté abierta.",
    organizations: "Organizaciones",
    invitations: "Invitaciones",
    server: "Servidor",
  },
  join: {
    title: "Unirse a un grupo",
    invitation: "Invitación",
    note: "Pega todo el texto que te envió quien administra el grupo.",
    group: "Grupo",
    organization: "Tu organización",
    why: "Compara tus números con los de otras organizaciones. Tu archivo se queda en esta computadora y solo salen números protegidos.",
    join: "Unirse",
    already: "Esta computadora ya está en este grupo.",
  },
  create: {
    title: "Crear un grupo",
    who: "Para quien invita a las organizaciones y propone los estudios.",
    name: "Nombre del grupo",
    organization: "Tu organización",
    organizationNote: "Déjalo vacío si solo administras el grupo y no aportas datos.",
    server: "Dirección del servidor",
    serverNote: "Te la da quien opera el servidor.",
    code: "Código",
    codeNote: "Solo si el servidor pide uno.",
    create: "Crear",
  },
  quarter: (quarter, year) => `Trimestre ${quarter} de ${year}`,
  templates: {
    income: {
      name: "Ingresos de cada día",
      start: {
        title: "¿Cuánto vendemos en un día normal?",
        purpose: "Para saber si un mes fue bueno o malo para todos, o solo para una organización.",
        label: "Ingresos del día",
        meaning: "Todo lo vendido en un día, con impuestos y sin ventas canceladas.",
        unit: "MXN",
        category: "Sector",
      },
    },
    spend: {
      name: "Gasto promedio",
      start: {
        title: "¿Cuánto gasta un cliente?",
        purpose: "Para saber si los clientes gastan más o menos que en lugares parecidos.",
        label: "Gasto de un cliente",
        meaning: "El total de una venta, con impuestos y sin ventas canceladas.",
        unit: "MXN",
        category: "Departamento",
      },
    },
    occupancy: {
      name: "Ocupación",
      start: {
        title: "¿Qué tan llenos estamos?",
        purpose: "Para saber si un mes fue flojo para todos, o solo para una organización.",
        label: "Ocupación",
        meaning: "Habitaciones usadas en un día, por cada 100 que se podían usar.",
        unit: "%",
        category: "Tipo de habitación",
      },
    },
    days: {
      name: "Días hasta una respuesta",
      start: {
        title: "¿Cuánto espera la gente por una respuesta?",
        purpose: "Para saber qué trámites tardan más aquí que en oficinas parecidas.",
        label: "Días hasta la respuesta",
        meaning: "Días desde la solicitud hasta su respuesta, con fines de semana.",
        unit: "días",
        category: "Tipo de trámite",
      },
    },
    own: { name: "Otro número" },
  },
  propose: {
    title: "Proponer un estudio",
    question: "Pregunta",
    purpose: "Para qué sirve la respuesta",
    numbers: "Número para comparar",
    label: "Nombre",
    meaning: "Qué significa exactamente",
    meaningNote:
      "Cada quien conecta una columna con este significado, así que di qué cuenta y qué no cuenta.",
    unit: "Unidad",
    decimals: "Decimales",
    min: "Mínimo aceptado",
    max: "Máximo aceptado",
    boundsNote:
      "Los números fuera de estos límites se dejan fuera, después de que la organización lo confirma.",
    commercial: "¿Es un precio, una venta o un costo?",
    yes: "Sí",
    no: "No",
    commercialNote:
      "Entonces el estudio solo tiene números de hace al menos 3 meses, porque los recientes entre competidores pueden violar la ley.",
    row: "Un número por cada",
    rows: { record: "Fila del archivo", day: "Día", week: "Semana", month: "Mes" },
    combine: {
      day: "Varias filas del mismo día",
      week: "Varias filas de la misma semana",
      month: "Varias filas del mismo mes",
    },
    combines: { sum: "Sumarlas", mean: "Promediarlas" },
    addNumber: "Agregar un número",
    newNumber: "Otro número",
    remove: (name) => `Quitar ${name}`,
    categories: "Categorías",
    category: "Nombre",
    levels: "Opciones",
    levelsNote:
      "Una en cada línea. Cada organización dice cuáles de sus palabras corresponden a cada opción.",
    addCategory: "Agregar una categoría",
    time: "Meses",
    unitOfTime: "Comparar cada",
    units: { month: "Mes", quarter: "Trimestre", year: "Año" },
    first: "Desde",
    last: "Hasta",
    participation: "Participación",
    group: "Organizaciones que necesita para empezar",
    groupNote: (members) => `El grupo tiene ${members}.`,
    decision: "Días para decidir",
    exchange: "Horas que una computadora puede estar apagada",
    exchangeNote: "Después de este tiempo el estudio sigue sin esa organización.",
    propose: "Proponer al grupo",
    flaws: {
      empty: "Escribe algo aquí.",
      text: "Este texto es demasiado largo, o tiene letras que nadie puede ver.",
      duplicate: "Otro tiene el mismo nombre.",
      order: "El final está antes del inicio.",
      bounds: "El máximo tiene que ser mayor que el mínimo.",
      other: "La aplicación no puede proponer este estudio.",
      too_large: "El estudio tiene demasiadas partes. Usa menos meses, opciones o números.",
      number: "Escribe un número entero.",
      range: (min, max) => `Escribe un número de ${min} a ${max}.`,
      smallGroup: (members, min) =>
        `El grupo tiene ${members} organizaciones, y un estudio necesita al menos ${min}.`,
      sameCategory: (name) => `“${name}” está dos veces.`,
      badCategory: (name) => `“${name}” es demasiado largo, o tiene letras que nadie puede ver.`,
      categories: (min, max) => `Escribe de ${min} a ${max} opciones.`,
    },
    outcome: {
      label: "Lo que sale y lo que regresa",
      sends: "Cada organización envía, protegido",
      has: "Si tiene datos suficientes",
      rows: {
        record: "Cuántas filas tiene",
        day: "Cuántos días tiene",
        week: "Cuántas semanas tiene",
        month: "Cuántos meses tiene",
      },
      average: "Su promedio, y el cuadrado de ese promedio",
      gets: "Todos reciben",
      group: "El promedio de las organizaciones",
      spread: "Qué tan distintas son las organizaciones",
      organizations: "Cuántas organizaciones hay",
      each: {
        month: (count, parts) =>
          `Esto para cada mes, opción y número: ${count === 1 ? "1 parte" : `${parts} partes`}.`,
        quarter: (count, parts) =>
          `Esto para cada trimestre, opción y número: ${count === 1 ? "1 parte" : `${parts} partes`}.`,
        year: (count, parts) =>
          `Esto para cada año, opción y número: ${count === 1 ? "1 parte" : `${parts} partes`}.`,
      },
      hidden: (min) => `Una parte con menos de ${min} organizaciones queda oculta.`,
      small: (group) =>
        `Con ${group} organizaciones, muchas partes del resultado pueden quedar ocultas. Un grupo más grande muestra más.`,
    },
  },
  invite: {
    organization: "Nombre de la organización",
    invite: "Invitar",
    waiting: "Todavía no están en el grupo",
    show: "Mostrar",
    title: (organization) => `Invitación para ${organization}`,
    note: (organization) =>
      `Envía este texto solo a ${organization}, que lo pega en su propia aplicación. Cualquiera que lo tenga puede unirse con este nombre.`,
  },
  copies: {
    title: "Copia",
    never:
      "Tu lugar en el grupo y tus resultados están solo en esta computadora. Con una copia puedes continuar desde otra.",
    old: (studies, count, day) =>
      studies === 1
        ? `Tu última copia es del ${day}. No tiene tu último estudio.`
        : `Tu última copia es del ${day}. No tiene tus últimos ${count} estudios.`,
    last: (day) => `Última copia: ${day}`,
    make: "Hacer una copia",
    fileName: (day) => `Federated Guild ${day}.guildcopy`,
    keyTitle: "Clave de la copia",
    keyNote:
      "Nadie puede abrir la copia sin esta clave, y la aplicación no la muestra otra vez. Guárdala aparte del archivo.",
    notCopied: "No copiaste la clave. Sin ella, nadie puede abrir esta copia.",
    keep: "Ya tengo la clave",
    back: "Continuar desde una copia",
    use: "Elegir el archivo de la copia",
    key: "Clave de la copia",
    restore: "Continuar desde esta copia",
  },
  copyField: {
    copy: "Copiar",
    copied: "Copiado",
    selected: "La aplicación no pudo copiarlo. El texto está seleccionado, así que presiona Ctrl y C.",
  },
  closing: {
    title: "Un estudio necesita esta computadora",
    why: "Tu organización está en un estudio que no ha terminado. Si la aplicación está cerrada, tu computadora no responde y tus números pueden quedar fuera del resultado.",
    close: "Cerrar",
    keep: "Dejarla abierta en segundo plano",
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
    license: "Licencia",
    apache: "Apache 2.0",
    licenses: "Licencias de sus partes",
    noLicenses: "La aplicación no pudo leer las licencias.",
    troubles: {
      read: "La aplicación no pudo leer tus preferencias, así que sigue las del sistema.",
      save: "La aplicación no pudo guardar esta elección. Funciona hasta que cierres la aplicación.",
    },
  },
  save: { table: "Guardar como CSV", saved: "Guardado." },
  file,
  history,
  result,
  study,
};
