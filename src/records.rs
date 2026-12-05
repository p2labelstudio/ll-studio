//! Finding a record: by anything in its data or the text printed on its label, or by its
//! number. Shared by the desktop's record search and the phone's record list.
use crate::{model::Project, render};

/// One label in the results.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The label (page) it is on, from 0.
    pub page: usize,
    /// Up to three of its values, to tell the records apart in a list.
    pub cells: Vec<String>,
    /// The text that matched best ("Column: value" for data), empty without a query.
    pub text: String,
    /// The whole query is one of its values (a scanned code).
    pub exact: bool,
    /// Not a match but "go to label N": the query was that number.
    pub number: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Search {
    /// Exact matches first, then in record order; a number query starts with that label.
    pub results: Vec<Found>,
    /// Labels that hold the query (the number entry not counted).
    pub total: usize,
    /// Labels in all.
    pub pages: usize,
}

/// Labels the project prints: its records (or series) across a multi-up row.
pub fn pages(p: &Project) -> usize {
    p.records().div_ceil(p.grid.count().max(1)).max(1)
}

/// Every label whose data or printed text holds all words of `query` (any case, any
/// order). An empty query lists every label with its values.
pub fn find(p: &Project, query: &str) -> Search {
    let query = query.trim();
    let words: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let total = pages(p);
    let per = p.grid.count().max(1);
    let exact = query.to_lowercase();
    let value_of = |t: &str| t.rsplit(": ").next().unwrap_or(t).trim().to_lowercase();
    // (rank, page, the label's main values, the text that matched)
    let mut found: Vec<(u8, usize, Vec<String>, String)> = Vec::new();
    for page in 0..total {
        // What this label holds: its records' cells, then the text printed on it.
        let mut texts: Vec<String> = Vec::new();
        let mut cells: Vec<String> = Vec::new();
        if let Some(d) = &p.data {
            for r in page * per..((page + 1) * per).min(d.count()) {
                for (h, cell) in d.headers.iter().zip(&d.rows[r]) {
                    if cell.trim().is_empty() || Some(h) == p.copies_column.as_ref() {
                        continue;
                    }
                    if r == page * per && cells.len() < 3 {
                        cells.push(cell.trim().to_string());
                    }
                    texts.push(format!("{h}: {cell}"));
                }
            }
        }
        for e in &p.elements {
            if let Ok(Some(t)) = render::resolved_content(p, e, page) {
                let t = t.trim().to_string();
                if !t.is_empty() && !t.starts_with("data:") && t.len() < 400 && !texts.contains(&t)
                {
                    if p.data.is_none() && cells.len() < 3 && !cells.contains(&t) {
                        cells.push(t.clone());
                    }
                    texts.push(t);
                }
            }
        }
        if words.is_empty() {
            found.push((1, page, cells, String::new()));
            continue;
        }
        let all = texts
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<Vec<_>>()
            .join("\n");
        if !words.iter().all(|w| all.contains(w.as_str())) {
            continue;
        }
        // Show the text that holds the most of the query.
        let best = texts
            .iter()
            .max_by_key(|t| {
                let l = t.to_lowercase();
                (
                    value_of(t) == exact || l == exact,
                    words.iter().filter(|w| l.contains(w.as_str())).count(),
                )
            })
            .cloned()
            .unwrap_or_default();
        let rank = if value_of(&best) == exact || best.to_lowercase() == exact {
            0
        } else {
            1
        };
        found.push((rank, page, cells, best));
    }
    found.sort_by_key(|f| (f.0, f.1));
    let count = found.len();
    let mut results = Vec::new();
    // A plain number is also "go to that label".
    if let Ok(n) = query.parse::<usize>() {
        if (1..=total).contains(&n) && !found.iter().any(|f| f.1 == n - 1 && f.0 == 0) {
            results.push(Found {
                page: n - 1,
                cells: Vec::new(),
                text: String::new(),
                exact: false,
                number: true,
            });
        }
    }
    results.extend(
        found
            .into_iter()
            .take(10_000)
            .map(|(rank, page, cells, text)| Found {
                page,
                cells,
                text,
                exact: rank == 0,
                number: false,
            }),
    );
    Search {
        results,
        total: count,
        pages: total,
    }
}
