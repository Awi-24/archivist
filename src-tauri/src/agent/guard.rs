//! Server-side guardrails: bind agent tools to the user's last explicit decision.

/// Infer a binding decision from free-text user messages (complaints, redirects).
pub fn infer_decision_from_user_text(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    if t.contains("new search")
        || t.contains("nova busca")
        || t.contains("find more paper")
        || t.contains("more papers")
        || t.contains("buscar mais")
        || t.contains("run a search")
        || (t.contains("before") && t.contains("screen"))
    {
        return Some(text.to_string());
    }
    if t.contains("modify") && t.contains("criteria")
        || t.contains("critério")
        || t.contains("inclusion criteria")
    {
        return Some(text.to_string());
    }
    None
}

fn wants_new_search(decision: &str) -> bool {
    let d = decision.to_lowercase();
    d.contains("new search")
        || d.contains("nova busca")
        || d.contains("find more")
        || d.contains("more paper")
        || d.contains("buscar mais")
        || d.contains("search again")
        || d.contains("run a new search")
}

fn wants_modify_criteria(decision: &str) -> bool {
    let d = decision.to_lowercase();
    (d.contains("modify") || d.contains("review") || d.contains("change"))
        && (d.contains("criteria") || d.contains("critério") || d.contains("inclusion"))
}

fn wants_inspect_only(decision: &str) -> bool {
    let d = decision.to_lowercase();
    d.contains("inspect") || d.contains("review specific") || d.contains("before proceeding")
}

/// If the tool contradicts `decision`, return an error message for the LLM.
pub fn tool_blocked_by_decision(tool_name: &str, decision: &str) -> Option<String> {
    if wants_new_search(decision) {
        match tool_name {
            "screen_titles" | "screen_abstracts" | "screen_fulltext" | "fetch_pdfs" => {
                return Some(format!(
                    "Tool `{tool_name}` blocked: user decision requires a new literature search first. \
                     Call `search_papers` (and optionally `filter_deterministic`) instead."
                ));
            }
            _ => {}
        }
    }
    if wants_modify_criteria(decision) {
        match tool_name {
            "screen_titles" | "screen_abstracts" | "screen_fulltext" | "fetch_pdfs" => {
                return Some(format!(
                    "Tool `{tool_name}` blocked: user wants to review or modify inclusion criteria first. \
                     Use `save_review_plan` or `ask_user` before screening."
                ));
            }
            _ => {}
        }
    }
    if wants_inspect_only(decision) {
        match tool_name {
            "fetch_pdfs" | "screen_fulltext" | "screen_abstracts" | "screen_titles" => {
                return Some(format!(
                    "Tool `{tool_name}` blocked: user asked to inspect papers before proceeding. \
                     Use `get_stats` or `read_pdf` instead."
                ));
            }
            _ => {}
        }
    }
    None
}

pub fn binding_user_message(answer: &str) -> String {
    format!(
        "User decision (binding): \"{answer}\". Follow only this path. \
         Do not call tools that contradict this choice. If unsure, use ask_user."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_screening_when_new_search_chosen() {
        assert!(tool_blocked_by_decision(
            "screen_abstracts",
            "Run a new search to find more papers"
        )
        .is_some());
        assert!(tool_blocked_by_decision("search_papers", "Run a new search").is_none());
    }
}
