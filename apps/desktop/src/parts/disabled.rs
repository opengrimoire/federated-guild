//! What a control that does nothing now has in common with the others like it.

use gpui::prelude::*;

/// Opacity of a control that does nothing now.
pub const DISABLED: f32 = 0.4;

/// Tells a screen reader that a control does nothing now. The control needs an id and a role.
pub fn says_disabled<E: StatefulInteractiveElement>(control: E, is_disabled: bool) -> E {
    if is_disabled {
        control.a11y_synthetic_children(|builder| builder.parent_node().set_disabled())
    } else {
        control
    }
}
