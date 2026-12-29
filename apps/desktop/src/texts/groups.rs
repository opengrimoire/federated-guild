//! Texts of the groups, of an invitation and of the first start.

use super::texts;

texts! {
    administers: "You administer this group.", "Tú administras este grupo.";
    waiting:
        "You joined. The administrator's computer adds your organization the next time that its app is open.",
        "Ya te uniste. La computadora de quien administra el grupo agrega a tu organización la próxima vez que su aplicación esté abierta.";
    organizations: "Organizations", "Organizaciones";
    invitations: "Invitations", "Invitaciones";
    server: "Server", "Servidor";

    join_title: "Join a group", "Unirse a un grupo";
    invitation: "Invitation", "Invitación";
    invitation_note:
        "Paste the whole text that the administrator sent you.",
        "Pega todo el texto que te envió quien administra el grupo.";
    group: "Group", "Grupo";
    own_organization: "Your organization", "Tu organización";
    why:
        "Compare your numbers with other organizations. Your file stays on this computer. Of your file, only protected numbers leave.",
        "Compara tus números con los de otras organizaciones. Tu archivo se queda en esta computadora. De tu archivo solo salen números protegidos.";
    join: "Join", "Unirse";
    already: "This computer is already in this group.", "Esta computadora ya está en este grupo.";

    create_title: "Create a group", "Crear un grupo";
    create_who:
        "For the person who invites the organizations and proposes the studies.",
        "Para quien invita a las organizaciones y propone los estudios.";
    group_name: "Name of the group", "Nombre del grupo";
    own_organization_note:
        "Leave it empty if you only administer the group and bring no data.",
        "Déjalo vacío si solo administras el grupo y no aportas datos.";
    address: "Address of the server", "Dirección del servidor";
    address_note:
        "The person who operates the server gives it to you. Anybody can operate one: the documentation of the project says how.",
        "Te la da quien opera el servidor. Cualquiera puede operar uno: la documentación del proyecto dice cómo.";
    code: "Code", "Código";
    code_note: "Only if the server asks for one.", "Solo si el servidor pide uno.";
    create: "Create", "Crear";

    organization_name: "Name of the organization", "Nombre de la organización";
    invite: "Invite", "Invitar";
    not_yet: "Not in the group yet", "Todavía no están en el grupo";
    show: "Show", "Mostrar";
    invitation_for(organization): "Invitation for {organization}", "Invitación para {organization}";
    send_note(organization):
        "Send this text only to {organization}, which pastes it in its own app. Whoever has it can join with this name. It works only one time.",
        "Envía este texto solo a {organization}, que lo pega en su propia aplicación. Cualquiera que lo tenga puede unirse con este nombre. Sirve una sola vez.";
}
