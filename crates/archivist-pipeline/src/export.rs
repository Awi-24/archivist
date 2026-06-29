use archivist_core::types::Record;
use archivist_storage::ScreeningEventLog;
use std::collections::HashMap;

// ── RIS ───────────────────────────────────────────────────────────────────────

/// Formats records as RIS (Research Information Systems), compatible with
/// EndNote, Zotero, and Mendeley.
pub fn to_ris(records: &[Record]) -> String {
    let mut out = String::new();
    for rec in records {
        out.push_str("TY  - JOUR\n");
        out.push_str(&format!("TI  - {}\n", rec.title));
        for author in &rec.authors {
            out.push_str(&format!("AU  - {}\n", author));
        }
        if let Some(year) = rec.year {
            out.push_str(&format!("PY  - {}\n", year));
        }
        if let Some(doi) = &rec.doi {
            out.push_str(&format!("DO  - {}\n", doi));
        }
        if let Some(abs) = &rec.abstract_text {
            // RIS fields may not span multiple lines — collapse newlines
            let abs_clean = abs.replace('\n', " ");
            out.push_str(&format!("AB  - {}\n", abs_clean));
        }
        out.push_str(&format!("N1  - Source: {}  ID: {}\n", rec.source, rec.source_id));
        out.push_str("ER  - \n\n");
    }
    out
}

// ── BibTeX ────────────────────────────────────────────────────────────────────

/// Formats records as BibTeX, compatible with LaTeX reference managers.
pub fn to_bib(records: &[Record]) -> String {
    let mut out = String::new();
    let mut keys_seen: HashMap<String, usize> = HashMap::new();

    for rec in records {
        let base_key = bib_key(rec);
        let n = keys_seen.entry(base_key.clone()).or_insert(0);
        let key = if *n == 0 { base_key.clone() } else { format!("{}{}", base_key, n) };
        *n += 1;

        out.push_str(&format!("@article{{{},\n", key));
        out.push_str(&format!("  title    = {{{}}},\n", bib_escape(&rec.title)));
        if !rec.authors.is_empty() {
            let authors = rec.authors.iter().map(|a| bib_escape(a)).collect::<Vec<_>>().join(" and ");
            out.push_str(&format!("  author   = {{{}}},\n", authors));
        }
        if let Some(year) = rec.year {
            out.push_str(&format!("  year     = {{{}}},\n", year));
        }
        if let Some(doi) = &rec.doi {
            out.push_str(&format!("  doi      = {{{}}},\n", doi));
        }
        if let Some(abs) = &rec.abstract_text {
            let clean = abs.replace('\n', " ");
            out.push_str(&format!("  abstract = {{{}}},\n", bib_escape(&clean)));
        }
        out.push_str(&format!("  note     = {{Source: {}}},\n", rec.source));
        out.push_str("}\n\n");
    }
    out
}

fn bib_key(rec: &Record) -> String {
    let author_part = rec.authors.first()
        .and_then(|a| a.split(',').next().or_else(|| a.split_whitespace().last()))
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_else(|| "anon".to_string());

    let year_part = rec.year.map(|y| y.to_string()).unwrap_or_else(|| "????".to_string());

    let title_part = rec.title
        .split_whitespace()
        .find(|w| w.len() > 3)
        .unwrap_or("untitled")
        .to_lowercase();

    let author_clean: String = author_part.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let title_clean: String = title_part.chars().filter(|c| c.is_ascii_alphanumeric()).collect();

    format!("{}{}{}", author_clean, year_part, title_clean)
}

fn bib_escape(s: &str) -> String {
    // BibTeX curly-brace fields don't need most escaping; just handle % and &
    s.replace('%', "\\%").replace('&', "\\&")
}

// ── CSV ───────────────────────────────────────────────────────────────────────

/// Exports records as CSV with all metadata fields.
pub fn to_csv(records: &[Record]) -> String {
    let mut out = String::new();
    out.push_str("id,review_id,title,authors,year,doi,source,source_id,screening_state,abstract\n");
    for rec in records {
        let authors = rec.authors.join("; ");
        out.push_str(&csv_row(&[
            &rec.id.to_string(),
            &rec.review_id.to_string(),
            &rec.title,
            &authors,
            &rec.year.map(|y| y.to_string()).unwrap_or_default(),
            rec.doi.as_deref().unwrap_or(""),
            &rec.source,
            &rec.source_id,
            &rec.screening_state,
            rec.abstract_text.as_deref().unwrap_or(""),
        ]));
    }
    out
}

// ── Audit log ─────────────────────────────────────────────────────────────────

/// Exports the complete AI screening audit trail as CSV.
pub fn audit_to_csv(events: &[ScreeningEventLog]) -> String {
    let mut out = String::new();
    out.push_str("timestamp,record_id,title,phase,decision,model,rationale\n");
    for ev in events {
        out.push_str(&csv_row(&[
            &ev.created_at.to_rfc3339(),
            &ev.record_id.to_string(),
            &ev.record_title,
            &ev.phase,
            &ev.decision,
            ev.model.as_deref().unwrap_or("human"),
            ev.rationale.as_deref().unwrap_or(""),
        ]));
    }
    out
}

// ── PRISMA flow diagram ───────────────────────────────────────────────────────

/// Generates an ASCII PRISMA 2020 flow diagram from state counts.
/// `counts` comes from `archivist_storage::count_records_by_state`.
pub fn prisma_flow(counts: &[(String, i64)]) -> String {
    let get = |state: &str| -> i64 {
        counts.iter().find(|(s, _)| s == state).map(|(_, c)| *c).unwrap_or(0)
    };

    let total_identified: i64 = counts.iter().map(|(_, c)| c).sum();
    let t1_included   = get("TitleInclude");
    let t1_excluded   = get("TitleExclude");
    let t1_uncertain  = get("TitleUncertain");
    let t1_screened   = t1_included + t1_excluded + t1_uncertain;

    let t2_included   = get("AbstractInclude");
    let t2_excluded   = get("AbstractExclude");
    let t2_uncertain  = get("AbstractUncertain");
    let t2_screened   = t2_included + t2_excluded + t2_uncertain;

    let fulltext      = get("FulltextFetched");
    let included      = get("Included");
    let excluded_final = get("Excluded");

    // Records remaining after T2 that entered T3 or are still pending
    let t3_assessed   = fulltext + included + excluded_final;

    let w = 58usize;
    let line = |s: &str| -> String {
        format!("│  {:<width$}│\n", s, width = w - 4)
    };
    let sep  = format!("├{}┤\n", "─".repeat(w - 2));
    let top  = format!("┌{}┐\n", "─".repeat(w - 2));
    let bot  = format!("└{}┘\n", "─".repeat(w - 2));
    let arr  = format!("{:>width$}\n", "↓", width = w / 2 + 1);
    let exc_box = |label: &str, n: i64| -> String {
        format!("{}{}{}{}", top, line(label), line(&format!("  n = {}", n)), bot)
    };

    let mut out = String::new();

    // ── IDENTIFICATION ──
    out.push_str(&top);
    out.push_str(&line("IDENTIFICATION"));
    out.push_str(&sep);
    out.push_str(&line(&format!("Records identified from sources: n = {}", total_identified)));
    out.push_str(&line("(duplicates removed at import via INSERT OR IGNORE)"));
    out.push_str(&bot);
    out.push_str(&arr);

    // ── SCREENING (T1) ──
    out.push_str(&top);
    out.push_str(&line("SCREENING — T1 Title"));
    out.push_str(&sep);
    out.push_str(&line(&format!("Records screened     : n = {}", t1_screened)));
    out.push_str(&line(&format!("  Include            : n = {}", t1_included)));
    out.push_str(&line(&format!("  Uncertain          : n = {}", t1_uncertain)));
    out.push_str(&line(&format!("  Excluded at title  : n = {}", t1_excluded)));
    out.push_str(&bot);
    out.push_str(&arr);

    // ── ELIGIBILITY (T2) ──
    out.push_str(&top);
    out.push_str(&line("ELIGIBILITY — T2 Abstract"));
    out.push_str(&sep);
    out.push_str(&line(&format!("Records assessed     : n = {}", t2_screened)));
    out.push_str(&line(&format!("  Include            : n = {}", t2_included)));
    out.push_str(&line(&format!("  Uncertain          : n = {}", t2_uncertain)));
    out.push_str(&line(&format!("  Excluded at abstract: n = {}", t2_excluded)));
    out.push_str(&bot);
    out.push_str(&arr);

    // ── FULL TEXT (T3) ──
    if t3_assessed > 0 {
        out.push_str(&top);
        out.push_str(&line("FULL-TEXT ASSESSMENT — T3 RAG"));
        out.push_str(&sep);
        out.push_str(&line(&format!("Records assessed     : n = {}", t3_assessed)));
        out.push_str(&line(&format!("  Awaiting review    : n = {}", fulltext)));
        out.push_str(&line(&format!("  Excluded           : n = {}", excluded_final)));
        out.push_str(&bot);
        out.push_str(&arr);
    }

    // ── INCLUDED ──
    out.push_str(&top);
    out.push_str(&line("INCLUDED"));
    out.push_str(&sep);
    out.push_str(&line(&format!("Studies included in review: n = {}", included)));
    out.push_str(&bot);

    let _ = exc_box; // reserved for future side-box layout
    out
}

/// Generates a Mermaid flowchart for embedding in Markdown/GitHub.
pub fn prisma_mermaid(counts: &[(String, i64)]) -> String {
    let get = |state: &str| -> i64 {
        counts.iter().find(|(s, _)| s == state).map(|(_, c)| *c).unwrap_or(0)
    };
    let total: i64 = counts.iter().map(|(_, c)| c).sum();
    let t1_ex = get("TitleExclude");
    let t2_ex = get("AbstractExclude");
    let incl  = get("Included");
    let excl  = get("Excluded");

    format!(
        "```mermaid\nflowchart TD\n\
         A[\"Identified\\nn={total}\"] --> B[\"Title screened\"]\n\
         B --> |\"Excluded at title\\nn={t1_ex}\"| X1[/excluded/]\n\
         B --> C[\"Abstract assessed\"]\n\
         C --> |\"Excluded at abstract\\nn={t2_ex}\"| X2[/excluded/]\n\
         C --> D[\"Full-text assessed\"]\n\
         D --> |\"Excluded\\nn={excl}\"| X3[/excluded/]\n\
         D --> E[\"Included\\nn={incl}\"]\n```\n",
        total = total,
        t1_ex = t1_ex,
        t2_ex = t2_ex,
        excl  = excl,
        incl  = incl,
    )
}

// ── CSV helpers ───────────────────────────────────────────────────────────────

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv_row(fields: &[&str]) -> String {
    let mut row = fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(",");
    row.push('\n');
    row
}
