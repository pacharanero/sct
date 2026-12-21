// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Local R4 ConceptMap views. Only the flat legacy-code associations written
//! by `sct sqlite` have the semantics of this projection. In particular, an
//! ExtendedMap with a blank rule is still not a SimpleMap.

use super::*;
use serde_json::{json, Value};

struct Map {
    id: &'static str,
    name: &'static str,
    source: &'static str,
}

const MAPS: &[Map] = &[
    Map {
        id: "ctv3-to-snomed",
        name: "Ctv3ToSnomed",
        source: "ctv3",
    },
    Map {
        id: "read2-to-snomed",
        name: "Read2ToSnomed",
        source: "read2",
    },
];

pub(super) const SEARCH: &[(&str, &str)] = &[
    ("_id", "token"),
    ("url", "uri"),
    ("name", "string"),
    ("status", "token"),
    ("source-system", "uri"),
    ("target-system", "uri"),
];

const SIMPLE: &str = "source_system = ?1 AND target_system = 'snomed'
    AND map_source = 'rf2_simple_map' AND map_refset = 'rf2-simplemap' AND active = 1
    AND map_group = 1 AND map_priority = 1 AND map_rule IS NULL AND map_advice IS NULL
    AND correlation IS NULL AND map_status IS NULL AND is_assured IS NULL
    AND source_term_code IS NULL AND target_description_id IS NULL AND metadata_json = '{}'";

fn sql_error(e: rusqlite::Error) -> FhirError {
    if e.sqlite_error_code() == Some(rusqlite::ErrorCode::OperationInterrupted) {
        FhirError::timeout("ConceptMap query exceeded the request deadline")
    } else {
        FhirError::exception(e.to_string())
    }
}

// Older databases without provenance columns cannot establish simple-map
// semantics. Do not guess from just the source and target systems.
fn has_schema(conn: &Connection) -> Result<bool, FhirError> {
    conn.query_row(
        "SELECT count(*) = 17 FROM pragma_table_info('crossmaps') WHERE name IN
        ('source_system','source_code','target_system','target_code','map_source','map_refset',
         'active','map_group','map_priority','map_rule','map_advice','correlation','map_status',
         'is_assured','source_term_code','target_description_id','metadata_json')",
        [],
        |row| row.get(0),
    )
    .map_err(sql_error)
}

impl Map {
    fn url(&self, base: &str) -> String {
        format!("{base}/ConceptMap/{}", self.id)
    }

    fn exists(&self, conn: &Connection) -> Result<bool, FhirError> {
        conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM crossmaps WHERE {SIMPLE})"),
            [self.source],
            |row| row.get(0),
        )
        .map_err(sql_error)
    }

    fn metadata(&self, url: &str) -> Value {
        // Only constant system names from MAPS enter the XHTML narrative.
        let description = format!("Local active simple-map associations from {} to SNOMED CT. Related codes need not be equivalent or currently active.", fhir::internal_to_system(self.source));
        json!({
            "resourceType":"ConceptMap", "id":self.id, "url":url, "name":self.name,
            "status":"active", "description":description,
            "text":{"status":"generated","div":format!(r#"<div xmlns="http://www.w3.org/1999/xhtml"><p>{description}</p></div>"#)}
        })
    }

    fn matches(&self, base: &str, params: &[(String, String)]) -> bool {
        params.iter().all(|(key, v)| match key.as_str() {
            "_id" => v == self.id,
            "url" => *v == self.url(base),
            "name" => self
                .name
                .to_ascii_lowercase()
                .starts_with(&v.to_ascii_lowercase()),
            "status" => v == "active",
            "source-system" => v == fhir::internal_to_system(self.source),
            "target-system" => v == fhir::SNOMED_SYSTEM,
            _ => false,
        })
    }
}

pub(super) async fn search(
    State(st): State<AppState>,
    headers: HeaderMap,
    RawQuery(q): RawQuery,
) -> Response {
    if let Some(r) = reject_xml(&headers) {
        return r;
    }
    let params = match parse_query(q.as_deref().unwrap_or_default()).and_then(|mut params| {
        take_format(&mut params)?;
        Ok(params)
    }) {
        Ok(params) => params,
        Err(e) => return fhir_err(e),
    };
    for (i, (key, value)) in params.iter().enumerate() {
        if !SEARCH.iter().any(|(name, _)| name == key)
            || value.trim().is_empty()
            || param(&params[..i], key).is_some()
            || value.contains([',', '|', '\\'])
        {
            return fhir_err(FhirError::invalid(format!(
                "unsupported, empty or repeated ConceptMap search parameter `{key}`"
            )));
        }
    }
    let base = st.impl_url.clone();
    let query = q.map(|q| format!("?{q}")).unwrap_or_default();
    run_db(&st, move |conn| {
        let tx = conn.transaction().map_err(sql_error)?;
        let mut entries = Vec::new();
        if has_schema(&tx)? {
            for map in MAPS {
                if map.matches(&base, &params) && map.exists(&tx)? {
                    let url = map.url(&base);
                    let mut summary = map.metadata(&url);
                    summary["meta"] = json!({"tag":[{"system":"http://terminology.hl7.org/CodeSystem/v3-ObservationValue", "code":"SUBSETTED"}]});
                    entries.push(json!({"fullUrl":url, "resource":summary, "search":{"mode":"match"}}));
                }
            }
        }
        let mut bundle = json!({
            "resourceType":"Bundle", "type":"searchset", "total":entries.len(),
            "link":[{"relation":"self","url":format!("{base}/ConceptMap{query}")}]
        });
        if !entries.is_empty() { bundle["entry"] = Value::Array(entries); }
        Ok(bundle)
    }).await
}

fn missing() -> FhirError {
    FhirError::not_found("no such installed ConceptMap")
}

pub(super) async fn read(
    State(st): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    RawQuery(q): RawQuery,
) -> Response {
    if let Some(r) = reject_xml(&headers) {
        return r;
    }
    match parse_query(q.as_deref().unwrap_or_default()).and_then(|mut params| {
        take_format(&mut params)?;
        Ok(params)
    }) {
        Ok(params) if params.is_empty() => {}
        Ok(_) => {
            return fhir_err(FhirError::invalid(
                "ConceptMap read accepts no query parameters other than `_format`",
            ))
        }
        Err(e) => return fhir_err(e),
    }
    let Some(map) = MAPS.iter().find(|m| m.id == id) else {
        return fhir_err(missing());
    };
    let base = st.impl_url.clone();
    run_db_reply(
        &st,
        move |conn, _| {
            let tx = conn.transaction().map_err(sql_error)?;
            if !has_schema(&tx)? {
                return Err(missing());
            }
            encode(&tx, map, &base, 64 * 1024 * 1024)
        },
        |body| ([(header::CONTENT_TYPE, "application/fhir+json")], body).into_response(),
    )
    .await
}

// A full release can contain over half a million links. Keep one bounded
// wire buffer, not an object tree per link. Only delimiters and field names
// are literal JSON; serde encodes every data value. Never send a partial map.
fn encode(conn: &Connection, map: &Map, base: &str, limit: usize) -> Result<Vec<u8>, FhirError> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT DISTINCT source_code, target_code FROM crossmaps
        WHERE {SIMPLE} ORDER BY source_code, target_code"
        ))
        .map_err(sql_error)?;
    let mut rows = stmt.query([map.source]).map_err(sql_error)?;
    let mut body = serde_json::to_vec(&map.metadata(&map.url(base))).unwrap();
    body.pop(); // reopen the metadata object
    body.extend_from_slice(br#","group":[{"source":"#);
    serde_json::to_writer(&mut body, fhir::internal_to_system(map.source)).unwrap();
    body.extend_from_slice(br#","target":"#);
    serde_json::to_writer(&mut body, fhir::SNOMED_SYSTEM).unwrap();
    body.extend_from_slice(br#","element":["#);
    let mut previous = String::new();
    while let Some(row) = rows.next().map_err(sql_error)? {
        let source: String = row.get(0).map_err(sql_error)?;
        let target: String = row.get(1).map_err(sql_error)?;
        if !valid_fhir_code(&source) || !valid_fhir_code(&target) {
            return Err(FhirError::exception("invalid stored ConceptMap code"));
        }
        if previous != source {
            if !previous.is_empty() {
                body.extend_from_slice(b"]},");
            }
            body.extend_from_slice(br#"{"code":"#);
            serde_json::to_writer(&mut body, &source).unwrap();
            body.extend_from_slice(br#","target":["#);
            previous = source;
        } else {
            body.push(b',');
        }
        body.extend_from_slice(br#"{"equivalence":"relatedto","code":"#);
        serde_json::to_writer(&mut body, &target).unwrap();
        body.push(b'}');
        if body.len() + 6 > limit {
            return Err(FhirError::too_costly(
                "ConceptMap exceeds the read size limit",
            ));
        }
    }
    if previous.is_empty() {
        return Err(missing());
    }
    body.extend_from_slice(b"]}]}]}");
    Ok(body)
}

/// Selection by canonical must not inherit other rows from the integrated
/// mapping engine, even when they happen to have the same source code.
pub(super) fn translate(
    conn: &mut Connection,
    base: &str,
    url: &str,
    source: &str,
    code: &str,
    target: &str,
) -> Result<Value, FhirError> {
    let map = MAPS
        .iter()
        .find(|map| map.url(base) == url)
        .ok_or_else(missing)?;
    if fhir::system_to_internal(source) != Some(map.source)
        || fhir::system_to_internal(target) != Some("snomed")
    {
        return Err(FhirError::invalid(
            "systems do not match the selected ConceptMap",
        ));
    }
    let tx = conn.transaction().map_err(sql_error)?;
    if !has_schema(&tx)? || !map.exists(&tx)? {
        return Err(missing());
    }
    let mut stmt = tx
        .prepare(&format!(
            "SELECT DISTINCT target_code FROM crossmaps WHERE {SIMPLE}
        AND source_code = ?2 ORDER BY target_code LIMIT 101"
        ))
        .map_err(sql_error)?;
    let mut rows = stmt.query([map.source, code]).map_err(sql_error)?;
    let mut matches = Vec::new();
    while let Some(row) = rows.next().map_err(sql_error)? {
        if matches.len() == 100 {
            return Err(FhirError::too_costly("more than 100 translation matches"));
        }
        let target: String = row.get(0).map_err(sql_error)?;
        if !valid_fhir_code(&target) {
            return Err(FhirError::exception("invalid stored ConceptMap code"));
        }
        matches.push(json!({"name":"match","part":[
            {"name":"equivalence","valueCode":"relatedto"},
            {"name":"concept","valueCoding":{"system":fhir::SNOMED_SYSTEM,"code":target}},
            {"name":"source","valueUri":url}
        ]}));
    }
    matches.insert(
        0,
        json!({"name":"result","valueBoolean":!matches.is_empty()}),
    );
    Ok(fhir::parameters(matches))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_read_escapes_codes_and_refuses_truncation() {
        let conn = Connection::open_in_memory().unwrap();
        crate::commands::ensure_crossmaps_schema(&conn).unwrap();
        let code = r#"a"},"target":[{\x"#;
        conn.execute("INSERT INTO crossmaps (source_system,source_code,target_system,target_code,map_refset,map_source,map_group,map_priority)
            VALUES ('ctv3',?1,'snomed','22298006','rf2-simplemap','rf2_simple_map',1,1)", [code]).unwrap();
        let read = |limit| encode(&conn, &MAPS[0], "https://example.org/fhir", limit);
        let body = read(2048).unwrap();
        let map: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(map["group"][0]["element"][0]["code"], code);
        assert_eq!(read(body.len()).unwrap(), body);
        assert_eq!(read(body.len() - 1).unwrap_err().code, "too-costly");
    }
}
