//! From what is typed into the search field to a query.

use super::Result;
use crate::text::{is_dense, is_unspaced};
use rusqlite::Connection;

#[derive(Debug, PartialEq)]
pub enum Search {
    Everything,
    /// An FTS5 expression: every word must occur, each as the start of a word.
    Index(String),
    /// Text that must occur as it is. For scripts without spaces, where the index sees a whole
    /// sentence as one word, and for signs, which it does not see at all.
    Scan(Vec<String>),
}

pub fn plan(text: &str) -> Search {
    let chunks: Vec<&str> = text.split_whitespace().collect();
    if chunks.is_empty() {
        return Search::Everything;
    }
    let unspaced = |c: char| is_dense(c) || is_unspaced(c) || matches!(c, '\u{30A0}'..='\u{30FF}');
    let indexed: Vec<String> = chunks
        .iter()
        .filter(|c| c.chars().any(char::is_alphanumeric))
        .map(|c| format!("\"{}\"*", c.replace('"', "\"\"")))
        .collect();
    if indexed.is_empty() || text.chars().any(unspaced) {
        return scan(&chunks);
    }
    Search::Index(indexed.join(" "))
}

fn scan(chunks: &[&str]) -> Search {
    let literal = |c: &&str| c.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    Search::Scan(chunks.iter().map(|c| format!("%{}%", literal(c))).collect())
}

/// A search for a piece from the middle of a word finds nothing in the index; looking through
/// the text itself then still does.
pub fn plan_for(conn: &Connection, table: &str, text: &str) -> Result<Search> {
    let plan = plan(text);
    if let Search::Index(query) = &plan {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM {table}_fts WHERE {table}_fts MATCH ?1)");
        if !conn.prepare_cached(&sql)?.query_row([query], |r| r.get::<_, bool>(0))? {
            return Ok(scan(&text.split_whitespace().collect::<Vec<_>>()));
        }
    }
    Ok(plan)
}

impl Search {
    /// Adds this search to a WHERE clause over `table`, whose text is in columns `a` and `b`.
    pub fn add_to(
        self,
        table: &str,
        (a, b): (&str, &str),
        sql: &mut String,
        values: &mut Vec<rusqlite::types::Value>,
    ) {
        match self {
            Search::Everything => {}
            Search::Index(query) => {
                values.push(query.into());
                let n = values.len();
                sql.push_str(&format!(
                    " AND row IN (SELECT rowid FROM {table}_fts WHERE {table}_fts MATCH ?{n})"
                ));
            }
            Search::Scan(patterns) => {
                for pattern in patterns {
                    values.push(pattern.into());
                    let n = values.len();
                    sql.push_str(&format!(" AND ({a} LIKE ?{n} ESCAPE '\\' OR {b} LIKE ?{n} ESCAPE '\\')"));
                }
            }
        }
    }
}
