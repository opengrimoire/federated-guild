use std::fmt::Display;

/// Writes one line about the program to the standard error output.
///
/// Nobody gives it a value, a secret, or the name of a file or a column of a member.
pub fn report(event: impl Display) {
    eprintln!(
        "{} {event}",
        jiff::Timestamp::now()
            .round(jiff::Unit::Second)
            .unwrap_or_default()
    );
}
