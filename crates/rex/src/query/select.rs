use sea_query::{Cond, Condition, Expr, ExprTrait, Func, Query, SelectStatement};
use serde_json::Value;

use super::typed::code_value;
use crate::error::Halt;
use crate::schema::{Column, Table};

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
    limit: Option<u64>,
    offset: Option<u64>,
}

impl SelectQuery {
    pub fn new(table: &'static Table) -> Self {
        Self { table, cond: Cond::all(), conditions: Vec::new(), order: Vec::new(), limit: None, offset: None }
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

    /// Human-readable conditions, for logs and tests: `["users.id = 7"]`.
    pub fn describe_conditions(&self) -> &[String] {
        &self.conditions
    }

    pub(crate) fn select_stmt(&self) -> SelectStatement {
        let mut stmt = Query::select();
        stmt.columns(self.table.columns.iter().map(|c| (c.table, c.name)))
            .from(self.table.name)
            .cond_where(self.cond.clone());
        for (column, order) in &self.order {
            let order = match order {
                Order::Asc => sea_query::Order::Asc,
                Order::Desc => sea_query::Order::Desc,
            };
            stmt.order_by((column.table, column.name), order);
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
        stmt.expr(Func::count(Expr::col(sea_query::Asterisk))).from(self.table.name).cond_where(self.cond.clone());
        stmt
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
