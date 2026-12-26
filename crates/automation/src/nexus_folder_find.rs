//! NexusOffice: `text_find` over the PDF files of a folder.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use pdfcraft_engine::nexus_folder_search::{Event, Limits, Query, Why, run};
use serde_json::{Value, json};

use super::error::{Result, ToolError, failed};
use super::{Args, Automation, file_access};

/// Files listed under `skipped` at most; `skipped_count` counts them all.
const MAX_SKIPPED: usize = 1000;
/// Characters of a system or parser message passed on.
const MAX_DETAIL: usize = 300;

/// The phrase and how it is matched.
pub(crate) fn query(a: &Args) -> Result<Query> {
    Ok(Query {
        text: a.str("query")?.to_string(),
        case_sensitive: a.opt_bool("case_sensitive")?.unwrap_or(false),
        whole_words: a.opt_bool("whole_words")?.unwrap_or(false),
        ignore_marks: a.opt_bool("ignore_marks")?.unwrap_or(false),
    })
}

impl Automation {
    pub(crate) fn nexus_folder_find(&self, a: &Args) -> Result<Value> {
        for other in ["doc", "start_page", "skip", "stop_at_limit"] {
            if a.0.get(other).is_some_and(|v| !v.is_null()) {
                return Err(ToolError::InvalidArgs(format!("{other} can't be combined with folder")));
            }
        }
        let query = query(a)?;
        if query.text.trim().is_empty() {
            return Err(ToolError::InvalidArgs("query is empty".into()));
        }
        let shown = a.str("folder")?;
        let folder = self.resolve(shown, false)?;
        if !folder.is_dir() {
            return Err(failed(format!("{shown} is not a folder")));
        }
        let limits = Limits {
            hits: usize::try_from(a.opt_int("limit")?.unwrap_or(500).max(1)).unwrap_or(usize::MAX),
            time: Some(Duration::from_secs(a.opt_int("max_seconds")?.unwrap_or(60).clamp(1, 3600).unsigned_abs())),
            ..Default::default()
        };
        // A link in the folder may lead to a file out of the folders this session may read.
        let allowed = |path: &Path| {
            let Ok(target) = path.canonicalize() else { return false };
            self.root.as_ref().is_none_or(|root| target.starts_with(root)) && self.check_roots(shown, &target, file_access::Access::Read).is_ok()
        };
        let (mut files, mut skipped) = (Vec::new(), Vec::new());
        let subfolders = a.opt_bool("subfolders")?.unwrap_or(true);
        let summary = run(&folder, subfolders, &query, &limits, &allowed, &AtomicBool::new(false), &mut |event| match event {
            Event::Found(f) => files.push(f),
            Event::Skipped(s) => skipped.push(s),
            Event::Listed(_) | Event::Searched => {}
        });
        files.sort_by(|a, b| a.path.cmp(&b.path));
        skipped.sort_by(|a, b| a.path.cmp(&b.path));
        let complete = skipped.is_empty() && summary.met.is_empty() && files.iter().all(|f| f.hits.len() == f.count);
        let files: Vec<Value> = files
            .iter()
            .map(|f| {
                let matches: Vec<Value> = f
                    .hits
                    .iter()
                    .map(|h| json!({ "page": h.page.saturating_add(1), "before": h.before, "text": h.text, "after": h.after }))
                    .collect();
                json!({ "path": f.path.to_string_lossy(), "count": f.count, "matches": matches })
            })
            .collect();
        let left: Vec<Value> = skipped
            .iter()
            .take(MAX_SKIPPED)
            .map(|s| {
                let mut out = json!({ "path": s.path.to_string_lossy(), "reason": s.why.code() });
                match &s.why {
                    Why::Damaged(m) | Why::Unreadable(m) if !m.is_empty() => out["detail"] = json!(m.chars().take(MAX_DETAIL).collect::<String>()),
                    Why::SomePages(n) => out["pages"] = json!(n),
                    _ => {}
                }
                out
            })
            .collect();
        Ok(
            json!({ "query": query.text, "folder": folder.to_string_lossy(), "files_searched": summary.files, "count": summary.count, "complete": complete,
            "files": files, "skipped_count": skipped.len(), "skipped": left,
            "limits_met": summary.met.iter().map(|m| m.code()).collect::<Vec<_>>() }),
        )
    }
}
