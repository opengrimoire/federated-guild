//! The columns of a file as a person chooses and recognizes them.

use std::collections::{HashMap, HashSet};

use gpui::SharedString;
use guild_app::FileView;
use guild_data::ColumnRef;

use crate::format::count;
use crate::parts::options::Choice;
use crate::texts::{Language, file};

/// What stands between the examples of a column.
const BETWEEN: &str = " · ";

/// The columns of a file with their names for the person. A page makes it once for all its controls.
pub struct Columns<'a> {
    names: Vec<(&'a ColumnRef, SharedString)>,
    places: HashMap<&'a ColumnRef, usize>,
    language: Language,
}

impl<'a> Columns<'a> {
    pub fn new(file: &'a FileView, language: Language) -> Self {
        let mut times: HashMap<&str, usize> = HashMap::new();
        for view in &file.columns {
            if let Some(name) = &view.column.name {
                *times.entry(name).or_default() += 1;
            }
        }
        let names: Vec<(&ColumnRef, SharedString)> = file
            .columns
            .iter()
            .map(|view| {
                let column = &view.column;
                let name = match &column.name {
                    None => file::unnamed(language, count(column.number)),
                    // The number says which of the columns with this name it is.
                    Some(name) if times.get(name.as_str()).is_some_and(|times| *times > 1) => {
                        file::repeated(language, name, count(column.number))
                    }
                    Some(name) => name.clone(),
                };
                (column, name.into())
            })
            .collect();
        let places = names.iter().enumerate();
        let places = places
            .map(|(place, (column, _))| (*column, place))
            .collect();
        Self {
            names,
            places,
            language,
        }
    }

    /// The name of a column for the person. A column that the file no longer has keeps the name that it had.
    pub fn name(&self, column: &ColumnRef) -> SharedString {
        let known = self
            .places
            .get(column)
            .and_then(|place| self.names.get(*place));
        match (known, &column.name) {
            (Some((_, name)), _) => name.clone(),
            (None, Some(name)) => name.into(),
            (None, None) => file::unnamed(self.language, count(column.number)).into(),
        }
    }

    /// The columns that nothing in a list uses, as choices.
    pub fn others(&self, used: &[&ColumnRef]) -> Vec<Choice<ColumnRef>> {
        let free = self.names.iter();
        let free = free.filter(|(column, _)| !used.contains(column));
        free.map(|(column, name)| Choice::new((*column).clone(), name.clone()))
            .collect()
    }

    /// The columns as choices, with the ones that fit best first.
    pub fn choices<T>(&self, best: &[ColumnRef], value: impl Fn(ColumnRef) -> T) -> Vec<Choice<T>> {
        let first: HashSet<&ColumnRef> = best.iter().collect();
        let known = best.iter().filter_map(|column| self.places.get(column));
        let known = known.map(|place| &self.names[*place]);
        let rest = self.names.iter();
        let rest = rest.filter(|(column, _)| !first.contains(column));
        known
            .chain(rest)
            .map(|(column, name)| Choice::new(value((*column).clone()), name.clone()))
            .collect()
    }
}

/// Whether the file has this column.
pub fn has(file: &FileView, column: &ColumnRef) -> bool {
    file.columns.iter().any(|view| view.column == *column)
}

/// Some values of a column, to recognize it.
pub fn examples(file: &FileView, column: &ColumnRef) -> Option<SharedString> {
    let view = file.columns.iter().find(|view| view.column == *column)?;
    (!view.examples.is_empty()).then(|| view.examples.join(BETWEEN).into())
}
