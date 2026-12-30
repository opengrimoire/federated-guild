//! Texts of the groups, of an invitation and of the first start.

use super::{Language, texts};

texts! {
    administers: line "You administer this group.", "Tú administras este grupo.";
    waiting: line
        "You joined, and the administrator's computer adds your organization when its app is open.",
        "Ya te uniste, y la computadora de quien administra te agrega cuando su aplicación esté abierta.";
    open: button "Open the group", "Abrir el grupo";
    organizations: label "Organizations", "Organizaciones";
    invitations: label "Invitations", "Invitaciones";
    server: label "Server", "Servidor";

    join_title: button "Join a group", "Unirse a un grupo";
    invitation: label "Invitation", "Invitación";
    invitation_note: help
        "Paste the whole text that the administrator of the group sent you. It works only one time.",
        "Pega todo el texto que te envió quien administra el grupo. Sirve una sola vez.";
    group: label "Group", "Grupo";
    own_organization: label "Your organization", "Tu organización";
    compare: line
        "Compare your numbers with other organizations.",
        "Compara tus números con los de otras organizaciones.";
    stays: line
        "Your file stays on this computer.",
        "Tu archivo se queda en esta computadora.";
    leaves: line
        "Of your file, only protected numbers leave.",
        "De tu archivo solo salen números protegidos.";
    no_invitation: title "You have no invitation?", "¿No tienes invitación?";
    join: button "Join", "Unirse";
    already: line "This computer is already in this group.", "Esta computadora ya está en este grupo.";

    create_title: button "Create a group", "Crear un grupo";
    create_who: line
        "You invite the organizations and propose the studies.",
        "Tú invitas a las organizaciones y propones los estudios.";
    group_name: label "Name of the group", "Nombre del grupo";
    own_organization_note: line
        "Leave it empty if you only administer the group and bring no data.",
        "Déjalo vacío si solo administras el grupo y no aportas datos.";
    address: label "Address of the server", "Dirección del servidor";
    address_note: help
        "The person who operates the server gives it to you. Anybody can operate one: the documentation of the project says how.",
        "Te la da quien opera el servidor. Cualquiera puede operar uno: la documentación del proyecto dice cómo.";
    code: label "Code", "Código";
    code_note: line "Only if the server asks for one.", "Solo si el servidor pide uno.";
    create: button "Create", "Crear";

    organization_name: label "Name of the organization", "Nombre de la organización";
    invite: button "Invite", "Invitar";
    not_yet: label "Not in the group yet", "Todavía no están en el grupo";
    show: button "Show", "Mostrar";
    invitation_for(organization): line "Invitation for {organization}", "Invitación para {organization}";
    send_note(organization): detail
        "Send this text only to {organization}, which pastes it in its own app. Whoever has it can join with this name. It works only one time.",
        "Envía este texto solo a {organization}, que lo pega en su propia aplicación. Cualquiera que lo tenga puede unirse con este nombre. Sirve una sola vez.";
}

/// Says what the app is for, before the first group: a gain, and what happens with the file.
pub fn why(language: Language) -> String {
    let (compare, stays, leaves) = (compare(language), stays(language), leaves(language));
    format!("{compare} {stays} {leaves}")
}
