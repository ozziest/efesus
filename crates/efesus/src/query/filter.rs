//! The parsed `q` filter. Built only by `parse_filter` (from the client's JSON, checked against
//! the endpoint's `Filters`), so every column in it is an allowed schema const and every value
//! has been converted to its column type.

use sea_query::extension::postgres::PgExpr;
use sea_query::{Cond, Condition, Expr, ExprTrait};

use super::Op;
use crate::schema::{Column, Relation};
use crate::value::SqlValue;

/// How the items of a group are joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connector {
    And,
    Or,
}

/// A column of the resource table, or of a `has_one` related table (joined as the relation's name).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FilterField {
    Column(Column),
    Related(Relation, Column),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FilterValue {
    None,
    One(SqlValue),
    Many(Vec<SqlValue>),
    Two(SqlValue, SqlValue),
}

/// One condition: `age > 18`.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterCond {
    pub field: FilterField,
    pub op: Op,
    pub(crate) value: FilterValue,
    /// The client's value as JSON, for `describe`.
    pub(crate) shown: String,
}

/// A `q` filter: a condition, or a group of filters joined by one connector.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    Cond(Box<FilterCond>),
    Group(Connector, Vec<Filter>),
}

impl FilterField {
    /// `age` or `role.title`.
    pub fn name(&self) -> String {
        match self {
            FilterField::Column(c) => c.name.to_string(),
            FilterField::Related(r, c) => format!("{}.{}", r.name, c.name),
        }
    }

    pub fn column(&self) -> Column {
        match self {
            FilterField::Column(c) | FilterField::Related(_, c) => *c,
        }
    }

    fn expr(&self) -> Expr {
        match self {
            FilterField::Column(c) => Expr::col((c.table, c.name)),
            // The related table is joined under the relation's name (see `SelectQuery::join`).
            FilterField::Related(r, c) => Expr::col((r.name, c.name)),
        }
    }
}

impl Filter {
    /// The relations this filter needs joined.
    pub fn relations(&self) -> Vec<Relation> {
        let mut out = Vec::new();
        self.collect_relations(&mut out);
        out
    }

    fn collect_relations(&self, out: &mut Vec<Relation>) {
        match self {
            Filter::Cond(c) => {
                if let FilterField::Related(r, _) = c.field
                    && !out.contains(&r)
                {
                    out.push(r);
                }
            }
            Filter::Group(_, items) => items.iter().for_each(|f| f.collect_relations(out)),
        }
    }

    /// `(age > 18 OR name like "%Ada%")`, for logs and tests.
    pub fn describe(&self) -> String {
        match self {
            Filter::Cond(c) => match c.value {
                FilterValue::None => format!("{} {}", c.field.name(), c.op.label()),
                _ => format!("{} {} {}", c.field.name(), c.op.label(), c.shown),
            },
            Filter::Group(connector, items) => {
                let joiner = if *connector == Connector::And { " AND " } else { " OR " };
                format!("({})", items.iter().map(Filter::describe).collect::<Vec<_>>().join(joiner))
            }
        }
    }

    pub(crate) fn condition(&self) -> Condition {
        match self {
            Filter::Cond(c) => Cond::all().add(c.expr()),
            Filter::Group(connector, items) => {
                let group = if *connector == Connector::And { Cond::all() } else { Cond::any() };
                items.iter().fold(group, |group, item| group.add(item.condition()))
            }
        }
    }
}

impl FilterCond {
    fn expr(&self) -> Expr {
        let col = self.field.expr();
        match (&self.op, &self.value) {
            (Op::Null, _) => col.is_null(),
            (Op::NotNull, _) => col.is_not_null(),
            (Op::Eq, FilterValue::One(v)) => col.eq(v.clone()),
            (Op::NotEq, FilterValue::One(v)) => col.ne(v.clone()),
            (Op::Gt, FilterValue::One(v)) => col.gt(v.clone()),
            (Op::Gte, FilterValue::One(v)) => col.gte(v.clone()),
            (Op::Lt, FilterValue::One(v)) => col.lt(v.clone()),
            (Op::Lte, FilterValue::One(v)) => col.lte(v.clone()),
            (Op::Like, FilterValue::One(v)) => col.like(like_pattern(v)),
            (Op::NotLike, FilterValue::One(v)) => col.not_like(like_pattern(v)),
            (Op::ILike, FilterValue::One(v)) => col.ilike(like_pattern(v)),
            (Op::NotILike, FilterValue::One(v)) => col.not_ilike(like_pattern(v)),
            (Op::In, FilterValue::Many(vs)) => col.is_in(vs.clone()),
            (Op::NotIn, FilterValue::Many(vs)) => col.is_not_in(vs.clone()),
            (Op::Between, FilterValue::Two(a, b)) => col.between(a.clone(), b.clone()),
            (Op::NotBetween, FilterValue::Two(a, b)) => col.not_between(a.clone(), b.clone()),
            // `parse_filter` pairs every operator with its value shape; anything else matches nothing.
            _ => Expr::val(false),
        }
    }
}

/// The pattern was converted to a string value by `parse_filter` (`*` → `%`).
fn like_pattern(value: &SqlValue) -> String {
    match value {
        SqlValue::String(Some(s)) => s.to_string(),
        _ => String::new(),
    }
}
