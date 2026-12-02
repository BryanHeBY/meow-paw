//! Persisted Connections view mode, column visibility, order, and widths.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ConnectionColumn {
    Host,
    Process,
    Download,
    Upload,
    DlSpeed,
    UlSpeed,
    Chains,
    Rule,
    Source,
    Destination,
    Type,
    Start,
}

impl ConnectionColumn {
    pub(crate) const ALL: [Self; 12] = [
        Self::Host,
        Self::Process,
        Self::Download,
        Self::Upload,
        Self::DlSpeed,
        Self::UlSpeed,
        Self::Chains,
        Self::Rule,
        Self::Source,
        Self::Destination,
        Self::Type,
        Self::Start,
    ];

    pub(crate) const fn default_width(self) -> u16 {
        match self {
            Self::Host => 220,
            Self::Process => 120,
            Self::Download => 88,
            Self::Upload => 88,
            Self::DlSpeed => 96,
            Self::UlSpeed => 96,
            Self::Chains => 170,
            Self::Rule => 160,
            Self::Source => 140,
            Self::Destination => 140,
            Self::Type => 110,
            Self::Start => 130,
        }
    }

    pub(crate) const fn default_visible(self) -> bool {
        !matches!(self, Self::Source | Self::Destination | Self::Start)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ConnectionTablePrefs {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub table_mode: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_columns: Vec<ConnectionColumn>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shown_columns: Vec<ConnectionColumn>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub column_order: Vec<ConnectionColumn>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub column_widths: BTreeMap<ConnectionColumn, u16>,
}

impl ConnectionTablePrefs {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn is_visible(&self, col: ConnectionColumn) -> bool {
        if self.hidden_columns.contains(&col) {
            return false;
        }
        if self.shown_columns.contains(&col) {
            return true;
        }
        col.default_visible()
    }

    pub(crate) fn ordered_columns(&self) -> Vec<ConnectionColumn> {
        let mut out = Vec::with_capacity(ConnectionColumn::ALL.len());
        for &col in &self.column_order {
            if !out.contains(&col) {
                out.push(col);
            }
        }
        for col in ConnectionColumn::ALL {
            if !out.contains(&col) {
                out.push(col);
            }
        }
        out
    }

    pub(crate) fn visible_columns(&self) -> Vec<ConnectionColumn> {
        let visible: Vec<_> = self
            .ordered_columns()
            .into_iter()
            .filter(|&col| self.is_visible(col))
            .collect();
        if visible.is_empty() {
            vec![ConnectionColumn::Host]
        } else {
            visible
        }
    }

    pub(crate) fn width(&self, col: ConnectionColumn) -> u16 {
        Self::bounded_width(
            self.column_widths
                .get(&col)
                .copied()
                .unwrap_or_else(|| col.default_width()),
        )
    }

    pub(crate) fn bounded_width(width: u16) -> u16 {
        width.clamp(64, 480)
    }

    pub(crate) fn set_visible(&mut self, col: ConnectionColumn, visible: bool) {
        self.hidden_columns.retain(|&c| c != col);
        self.shown_columns.retain(|&c| c != col);
        if visible && !col.default_visible() {
            self.shown_columns.push(col);
        } else if !visible && col.default_visible() {
            self.hidden_columns.push(col);
        }
    }

    pub(crate) fn move_column(&mut self, col: ConnectionColumn, earlier: bool) {
        let mut order = self.ordered_columns();
        let Some(pos) = order.iter().position(|&c| c == col) else {
            return;
        };
        let target = if earlier {
            pos.saturating_sub(1)
        } else {
            (pos + 1).min(order.len() - 1)
        };
        if target != pos {
            order.swap(pos, target);
            if order.as_slice() == ConnectionColumn::ALL {
                self.column_order.clear();
            } else {
                self.column_order = order;
            }
        }
    }

    pub(crate) fn adjust_width(&mut self, col: ConnectionColumn, delta: i16) {
        self.set_width(col, self.width(col).saturating_add_signed(delta));
    }

    pub(crate) fn set_width(&mut self, col: ConnectionColumn, width: u16) {
        let next = Self::bounded_width(width);
        if next == col.default_width() {
            self.column_widths.remove(&col);
        } else {
            self.column_widths.insert(col, next);
        }
    }
}

impl super::Preferences {
    pub(crate) fn connection_table(&self) -> &ConnectionTablePrefs {
        &self.selected.connection_table
    }

    pub(crate) fn update_connection_table(
        &mut self,
        update: impl FnOnce(&mut ConnectionTablePrefs),
    ) -> std::io::Result<()> {
        self.persist(|next| {
            update(&mut next.connection_table);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Preferences;

    #[test]
    fn connection_table_prefs_round_trip_order_visibility_and_widths() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("preferences.json");
        let mut prefs = Preferences::open(file.clone()).unwrap();
        assert!(!prefs.connection_table().table_mode);
        assert!(prefs.connection_table().is_visible(ConnectionColumn::Host));
        assert!(
            !prefs
                .connection_table()
                .is_visible(ConnectionColumn::Source)
        );

        prefs
            .update_connection_table(|t| {
                t.table_mode = true;
                t.set_visible(ConnectionColumn::Source, true);
                t.set_visible(ConnectionColumn::Process, false);
                t.move_column(ConnectionColumn::Process, true);
                t.adjust_width(ConnectionColumn::Host, 40);
            })
            .unwrap();

        let reopened = Preferences::open(file).unwrap();
        let table = reopened.connection_table();
        assert!(table.table_mode);
        assert!(table.is_visible(ConnectionColumn::Source));
        assert!(!table.is_visible(ConnectionColumn::Process));
        assert_eq!(table.ordered_columns()[0], ConnectionColumn::Process);
        assert_eq!(table.width(ConnectionColumn::Host), 260);
    }
}
