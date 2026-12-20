//! Data access. Queries are checked at runtime (`sqlx::query_as`), so the
//! build doesn't need a database.

pub mod items;
