use sea_query::{Cond, Condition, Expr, ExprTrait, Func, JoinType, NullOrdering, Query, SelectStatement};
use serde_json::Value;

use super::typed::code_value;
use crate::error::Halt;
use crate::schema::{Column, Relation, Table};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    Asc,
    Desc,
}

/// A `SELECT` on one table. Handlers build it; `before_query` hooks can narrow it:
///
/// ```ignore
/// ctx.query.where_eq(posts::USER_ID, user_id)?;
/// ```
///
/// It always selects the table's generated columns explicitly (never `*`), so every row can be
/// decoded with the schema types.
#[derive(Debug, Clone)]
pub struct SelectQuery {
    table: &'static Table,
    cond: Condition,
    conditions: Vec<String>,
    order: Vec<(Column, Order)>,
    /// `LEFT JOIN remote AS <relation name>` for related filters (has_one only).
    joins: Vec<Relation>,
    limit: Option<u64>,
    offset: Option<u64>,
}

impl SelectQuery {
    pub fn new(table: &'static Table) -> Self {
        Self {
            table,
            cond: Cond::all(),
            conditions: Vec::new(),
            order: Vec::new(),
            joins: Vec::new(),
            limit: None,
            offset: None,
        }
    }

    pub fn table(&self) -> &'static Table {
        self.table
    }

    /// `AND column = value`. The value is converted to the column type; a mismatch (or a column
    /// of another table) is a programmer error and returns a 500 with an explanation.
    pub fn where_eq(&mut self, column: Column, value: impl Into<Value>) -> Result<&mut Self, Halt> {
        let value = value.into();
        if Value::is_null(&value) {
            return self.where_null(column);
        }
        let typed = code_value("where_eq", self.table, column, &value)?;
        self.add(Expr::col((column.table, column.name)).eq(typed), format!("{} = {value}", column.qualified()));
        Ok(self)
    }

    /// `AND column IS NULL`.
    pub fn where_null(&mut self, column: Column) -> Result<&mut Self, Halt> {
        self.check(column, "where_null")?;
        self.add(Expr::col((column.table, column.name)).is_null(), format!("{} IS NULL", column.qualified()));
        Ok(self)
    }

    /// `AND column IS NOT NULL`.
    pub fn where_not_null(&mut self, column: Column) -> Result<&mut Self, Halt> {
        self.check(column, "where_not_null")?;
        self.add(Expr::col((column.table, column.name)).is_not_null(), format!("{} IS NOT NULL", column.qualified()));
        Ok(self)
    }

    /// Appends an `ORDER BY` column.
    pub fn order_by(&mut self, column: Column, order: Order) -> Result<&mut Self, Halt> {
        self.check(column, "order_by")?;
        self.order.push((column, order));
        Ok(self)
    }

    pub fn limit(&mut self, limit: u64) -> &mut Self {
        self.limit = Some(limit);
        self
    }

    pub fn offset(&mut self, offset: u64) -> &mut Self {
        self.offset = Some(offset);
        self
    }

    /// `AND column IN (..)` with already typed values (include loading).
    pub(crate) fn where_in(&mut self, column: Column, values: Vec<crate::value::SqlValue>) -> Result<&mut Self, Halt> {
        self.check(column, "where_in")?;
        let text = format!("{} IN ({} values)", column.qualified(), values.len());
        self.add(Expr::col((column.table, column.name)).is_in(values), text);
        Ok(self)
    }

    /// True when the query already orders by `column`.
    pub fn is_ordered_by(&self, column: Column) -> bool {
        self.order.iter().any(|(c, _)| *c == column)
    }

    /// `AND (<group>)`: the client's `q` filter, as one parenthesized group.
    pub(crate) fn and_group(&mut self, group: Condition, text: String) {
        self.cond = std::mem::replace(&mut self.cond, Cond::all()).add(group);
        self.conditions.push(text);
    }

    /// `LEFT JOIN <remote table> AS <relation name> ON <name>.<key> = <table>.<fk>`, once per relation.
    pub(crate) fn join(&mut self, relation: Relation) {
        if !self.joins.contains(&relation) {
            self.joins.push(relation);
        }
    }

    /// Human-readable conditions, for logs and tests: `["users.id = 7"]`.
    pub fn describe_conditions(&self) -> &[String] {
        &self.conditions
    }

    pub(crate) fn select_stmt(&self) -> SelectStatement {
        let mut stmt = Query::select();
        stmt.columns(self.table.columns.iter().map(|c| (c.table, c.name))).from(self.table.name);
        self.add_joins(&mut stmt);
        stmt.cond_where(self.cond.clone());
        for (column, order) in &self.order {
            let order = match order {
                Order::Asc => sea_query::Order::Asc,
                Order::Desc => sea_query::Order::Desc,
            };
            // NULLs last in both directions, on every backend (SQLite and PostgreSQL disagree
            // by default), so the same request gives the same order everywhere.
            stmt.order_by_with_nulls((column.table, column.name), order, NullOrdering::Last);
        }
        if let Some(limit) = self.limit {
            stmt.limit(limit);
        }
        if let Some(offset) = self.offset {
            stmt.offset(offset);
        }
        stmt
    }

    pub(crate) fn count_stmt(&self) -> SelectStatement {
        let mut stmt = Query::select();
        stmt.expr(Func::count(Expr::col(sea_query::Asterisk))).from(self.table.name);
        self.add_joins(&mut stmt);
        stmt.cond_where(self.cond.clone());
        stmt
    }

    /// Joined under the relation's name, so a self-relation (categories → categories) works and
    /// filter columns are never ambiguous. Only schema identifiers become SQL.
    fn add_joins(&self, stmt: &mut SelectStatement) {
        for relation in &self.joins {
            let (local, remote) = (relation.local, relation.remote);
            stmt.join_as(
                JoinType::LeftJoin,
                remote.table,
                relation.name,
                Expr::col((relation.name, remote.name)).equals((local.table, local.name)),
            );
        }
    }

    fn add(&mut self, expr: Expr, text: String) {
        self.cond = std::mem::replace(&mut self.cond, Cond::all()).add(expr);
        self.conditions.push(text);
    }

    fn check(&self, column: Column, op: &str) -> Result<(), Halt> {
        if self.table.contains(&column) {
            Ok(())
        } else {
            Err(Halt::internal(format!("{op}: {} is not a column of {}", column.qualified(), self.table.name)))
        }
    }
}
