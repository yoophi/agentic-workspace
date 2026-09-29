//! Conservative original v1/v2/v3 SQLite layout compatibility. All statements
//! against the input connection are read-only. Static DDL is executed only in a
//! separate empty in-memory reference, never against source/archive data.
use super::schema_verifier::FixtureFailure;
use rusqlite::Connection;

// Token comparison preserves literal/quoted bytes; it does not remove spaces
// inside private strings or conflate adjacent identifiers. This is a closed
// template recognizer, not a general SQL equivalence or future migration engine.
fn tokens(sql: &str) -> Result<Vec<Vec<u8>>, FixtureFailure> {
    let b = sql.as_bytes();
    let mut i = 0;
    let mut result = Vec::new();
    while i < b.len() {
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        if matches!(b[i], b'\'' | b'"' | b'`' | b'[') {
            let close = if b[i] == b'[' { b']' } else { b[i] };
            i += 1;
            loop {
                if i >= b.len() {
                    return Err(FixtureFailure::UnsupportedSchema);
                }
                if b[i] == close {
                    i += 1;
                    if close != b']' && b.get(i) == Some(&close) {
                        i += 1;
                    } else {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            result.push(b[start..i].to_vec());
        } else if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            result.push(b[start..i].iter().map(u8::to_ascii_lowercase).collect());
        } else {
            result.push(vec![b[i]]);
            i += 1;
        }
    }
    Ok(result)
}
type SchemaObject = (String, String, String, Option<Vec<Vec<u8>>>);
fn objects(db: &Connection) -> Result<Vec<SchemaObject>, FixtureFailure> {
    let mut stmt = db
        .prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name LIMIT 65")
        .map_err(|_| FixtureFailure::InvalidDatabase)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(|_| FixtureFailure::InvalidDatabase)?;
    let mut result = Vec::new();
    for row in rows {
        let (kind, name, table, sql) = row.map_err(|_| FixtureFailure::InvalidDatabase)?;
        if sql.as_ref().is_some_and(|s| s.len() > 64 * 1024) || result.len() >= 64 {
            return Err(FixtureFailure::QuotaExceeded);
        }
        result.push((kind, name, table, sql.as_deref().map(tokens).transpose()?));
    }
    Ok(result)
}
pub(super) fn verify(db: &Connection, version: u32) -> Result<(), FixtureFailure> {
    let ddl = crate::infrastructure::sqlite_ledger::historical_fixture_ddl(version)
        .ok_or(FixtureFailure::UnsupportedSchema)?;
    let reference = Connection::open_in_memory().map_err(|_| FixtureFailure::InvalidDatabase)?;
    for statement in ddl {
        reference
            .execute_batch(statement)
            .map_err(|_| FixtureFailure::InvalidDatabase)?;
    }
    if objects(db)? != objects(&reference)? {
        return Err(FixtureFailure::UnsupportedSchema);
    }
    Ok(())
}
