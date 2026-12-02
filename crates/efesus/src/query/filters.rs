use super::Op;
use crate::schema::{Column, Relation};

/// Which columns a client may filter on with `q`, and with which operators. Nothing is allowed
/// unless listed:
///
/// ```ignore
/// .filter(Filters::new()
///     .column(users::AGE, Ops::COMPARE)                 // =, <>, >, >=, <, <=
///     .column(users::NAME, [Op::Eq, Op::Like])
///     .related(USER_ROLE, roles::TITLE, [Op::Eq]))      // ?q={"role.title":"Admin"}
/// ```
#[derive(Clone, Debug, Default)]
pub struct Filters {
    pub(crate) columns: Vec<(Column, Vec<Op>)>,
    pub(crate) related: Vec<(Relation, Column, Vec<Op>)>,
}

impl Filters {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allows `ops` on a column of the resource table. Calling it again for the same column adds
    /// operators.
    pub fn column(mut self, column: Column, ops: impl AsRef<[Op]>) -> Self {
        let ops = ops.as_ref();
        match self.columns.iter_mut().find(|(c, _)| *c == column) {
            Some((_, existing)) => extend_unique(existing, ops),
            None => self.columns.push((column, dedup(ops))),
        }
        self
    }

    /// Allows `ops` on a column of a `has_one` related table: `?q={"<relation name>.<column>": ..}`.
    /// Efesus adds one `LEFT JOIN` per relation used.
    pub fn related(mut self, relation: Relation, column: Column, ops: impl AsRef<[Op]>) -> Self {
        let ops = ops.as_ref();
        match self.related.iter_mut().find(|(r, c, _)| *r == relation && *c == column) {
            Some((_, _, existing)) => extend_unique(existing, ops),
            None => self.related.push((relation, column, dedup(ops))),
        }
        self
    }

    /// `age: =, >, < · role.title: =`, for `--explain`.
    pub fn describe(&self) -> String {
        let ops = |ops: &[Op]| ops.iter().map(Op::label).collect::<Vec<_>>().join(", ");
        let mut parts: Vec<String> = self.columns.iter().map(|(c, o)| format!("{}: {}", c.name, ops(o))).collect();
        parts.extend(self.related.iter().map(|(r, c, o)| format!("{}.{}: {}", r.name, c.name, ops(o))));
        parts.join(" · ")
    }
}

fn dedup(ops: &[Op]) -> Vec<Op> {
    let mut out = Vec::new();
    extend_unique(&mut out, ops);
    out
}

fn extend_unique(into: &mut Vec<Op>, ops: &[Op]) {
    for op in ops {
        if !into.contains(op) {
            into.push(*op);
        }
    }
}
