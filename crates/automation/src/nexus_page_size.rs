//! NexusOffice: `page_set_box` with `paper` or `white_margins`: another paper size, and pages cut
//! to what is on them.

use pdfcraft_engine::Edit;
use pdfcraft_engine::nexus_page_size::{Look, PAPERS, PageSize, cut_margins, paper};
use serde_json::Value;

use crate::error::{Result, ToolError};
use crate::{Args, Automation};

impl Automation {
    /// The edit those arguments ask for; `None` when `a` has neither.
    pub(crate) fn nexus_page_size(&self, a: &Args, pages: &[usize]) -> Result<Option<Edit>> {
        let invalid = |m: String| ToolError::InvalidArgs(m);
        let margins = a.opt_bool("white_margins")?.unwrap_or(false);
        let Some(wanted) = a.get("paper") else {
            if !margins {
                return Ok(None);
            }
            let keep = a.opt_num("keep")?.unwrap_or(0.0);
            let edit = cut_margins(&Look::at(self.doc(a)?), pages, keep, &|| true).map_err(ToolError::Failed)?;
            return edit.map(Some).ok_or_else(|| ToolError::Failed("the pages are blank: there are no margins to cut".into()));
        };
        if margins || a.get("margins").is_some() || a.get("rect").is_some() {
            return Err(invalid("pass one of paper, white_margins, margins or rect".into()));
        }
        let (width, height) = match wanted {
            Value::String(name) => paper(name).ok_or_else(|| {
                let names: Vec<&str> = PAPERS.iter().map(|(n, ..)| *n).collect();
                invalid(format!("unknown paper {name:?}; use {} or [width, height] in points", names.join(", ")))
            })?,
            Value::Array(v) => match v.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>().as_deref() {
                Some(&[w, h]) => (w, h),
                _ => return Err(invalid("paper must be a name or [width, height] in points".into())),
            },
            _ => return Err(invalid("paper must be a name or [width, height] in points".into())),
        };
        let size = PageSize { width, height, fit: a.opt_bool("fit")?.unwrap_or(true), turn: a.opt_bool("turn")?.unwrap_or(true) };
        Ok(Some(Edit::ChangePageSize { pages: pages.to_vec(), size }))
    }
}
