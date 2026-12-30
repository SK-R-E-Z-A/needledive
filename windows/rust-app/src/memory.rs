use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Fact {
    pub project: String,
    pub text: String,
    pub source: String,
    #[serde(default = "default_category")]
    pub category: String,
    pub updated: u64,
}

fn default_category() -> String {
    "general".into()
}

pub const CATEGORIES: &[&str] = &["architecture", "decision", "workflow", "constraint", "general"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsolidationReport {
    pub removed_duplicates: usize,
    pub removed_subsumed: usize,
    pub total_remaining: usize,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub facts: Vec<Fact>,
    pub routines: BTreeMap<String, u64>,
    pub routine_actions: BTreeMap<String, String>,
    /// Named multi-step routines: normalized name -> ordered command phrases.
    #[serde(default)]
    pub sequences: BTreeMap<String, Vec<String>>,
    pub limit_mb: usize,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            facts: vec![],
            routines: BTreeMap::new(),
            routine_actions: BTreeMap::new(),
            sequences: BTreeMap::new(),
            limit_mb: 200,
        }
    }
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn normalized(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn canonical(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn category_rank(cat: &str) -> usize {
    CATEGORIES
        .iter()
        .position(|c| *c == cat.to_lowercase())
        .unwrap_or(CATEGORIES.len())
}

impl Memory {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > self.limit_mb.clamp(10, 2048) * 1024 * 1024 {
            return Err("Memory budget reached. Consolidate or remove facts first.".into());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, bytes).map_err(|e| e.to_string())
    }
    pub fn size_bytes(&self) -> usize {
        serde_json::to_vec(self).map(|b| b.len()).unwrap_or(0)
    }
    pub fn fact_count_for(&self, project: &str) -> usize {
        let target = normalized(project);
        self.facts
            .iter()
            .filter(|f| normalized(&f.project) == target)
            .count()
    }
    pub fn add(&mut self, project: &str, text: &str, source: &str) -> bool {
        self.add_with_category(project, text, source, "general")
    }
    pub fn add_with_category(
        &mut self,
        project: &str,
        text: &str,
        source: &str,
        category: &str,
    ) -> bool {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 2000 {
            return false;
        }
        let proj_key = normalized(project);
        let text_key = canonical(text);
        if self
            .facts
            .iter()
            .any(|f| normalized(&f.project) == proj_key && canonical(&f.text) == text_key)
        {
            return false;
        }
        let cat = {
            let c = category.trim().to_lowercase();
            if CATEGORIES.contains(&c.as_str()) {
                c
            } else {
                "general".into()
            }
        };
        self.facts.push(Fact {
            project: project.trim().into(),
            text: text.into(),
            source: source.into(),
            category: cat,
            updated: now(),
        });
        true
    }
    pub fn consolidate(&mut self) -> ConsolidationReport {
        let mut report = ConsolidationReport::default();
        self.facts
            .sort_by_key(|f| (std::cmp::Reverse(f.updated), std::cmp::Reverse(f.text.len())));
        let mut seen = std::collections::HashSet::new();
        let before_dedup = self.facts.len();
        self.facts
            .retain(|f| seen.insert((normalized(&f.project), canonical(&f.text))));
        report.removed_duplicates = before_dedup - self.facts.len();

        // Drop shorter facts that are fully subsumed as whole-token phrases inside a longer fact
        // in the same project and category.
        let mut keep = vec![true; self.facts.len()];
        let keys: Vec<(String, String, String)> = self
            .facts
            .iter()
            .map(|f| {
                (
                    normalized(&f.project),
                    f.category.to_lowercase(),
                    format!(" {} ", canonical(&f.text)),
                )
            })
            .collect();
        for i in 0..self.facts.len() {
            let trimmed_i = keys[i].2.trim();
            if trimmed_i.len() < 20 || trimmed_i.split(' ').count() < 4 {
                continue;
            }
            for j in 0..self.facts.len() {
                if i == j || !keep[j] {
                    continue;
                }
                if keys[i].0 == keys[j].0
                    && keys[i].1 == keys[j].1
                    && keys[j].2.len() > keys[i].2.len()
                    && keys[j].2.contains(&keys[i].2)
                {
                    keep[i] = false;
                    report.removed_subsumed += 1;
                    break;
                }
            }
        }
        let mut idx = 0;
        self.facts.retain(|_| {
            let retained = keep[idx];
            idx += 1;
            retained
        });
        report.total_remaining = self.facts.len();
        report
    }
    pub fn context(&self, project: &str) -> String {
        let target = normalized(project);
        let mut items: Vec<&Fact> = self
            .facts
            .iter()
            .filter(|f| normalized(&f.project) == target)
            .collect();
        items.sort_by_key(|f| (category_rank(&f.category), std::cmp::Reverse(f.updated)));
        items.truncate(40);
        let mut out = String::new();
        for f in items {
            let line = if f.category.is_empty() || f.category == "general" {
                format!("- {}\n", f.text)
            } else {
                format!("- [{}] {}\n", f.category, f.text)
            };
            if out.chars().count() + line.chars().count() > 6000 {
                break;
            }
            out.push_str(&line);
        }
        out.trim_end().to_owned()
    }
    pub fn record_routine(&mut self, project: &str, command: &str, action: &str) {
        let command = normalized(command);
        if !command.is_empty() && command.chars().count() <= 200 {
            let key = format!("{}\n{}", normalized(project), command);
            *self.routines.entry(key.clone()).or_default() += 1;
            self.routine_actions.insert(key, action.into());
        }
    }
    pub fn routine(&self, project: &str, command: &str) -> Option<&str> {
        let key = format!("{}\n{}", normalized(project), normalized(command));
        if self.routines.get(&key).copied().unwrap_or(0) >= 2 {
            self.routine_actions.get(&key).map(String::as_str)
        } else {
            None
        }
    }
    /// Saves a named multi-step routine. Steps are the request phrases to interpret in order.
    pub fn save_sequence(&mut self, name: &str, steps: &[String]) -> bool {
        let key = normalized(name);
        if key.is_empty() || key.chars().count() > 60 || key.starts_with("run ") {
            return false;
        }
        let steps: Vec<String> = steps
            .iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty() && s.chars().count() <= 300)
            .take(12)
            .collect();
        if steps.is_empty() {
            return false;
        }
        self.sequences.insert(key, steps);
        true
    }
    pub fn remove_sequence(&mut self, name: &str) -> bool {
        self.sequences.remove(&normalized(name)).is_some()
    }
    /// Finds a saved routine mentioned by the request ("morning setup", "run morning setup").
    pub fn find_sequence(&self, text: &str) -> Option<(String, Vec<String>)> {
        let key = normalized(text);
        if let Some(steps) = self.sequences.get(&key) {
            return Some((key, steps.clone()));
        }
        for prefix in ["run routine ", "start routine ", "run ", "start ", "do ", "play "] {
            if let Some(rest) = key.strip_prefix(prefix) {
                if let Some(steps) = self.sequences.get(rest) {
                    return Some((rest.to_owned(), steps.clone()));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dedup_and_project_context() {
        let mut m = Memory::default();
        assert!(m.add("A", "UI uses services", "manual"));
        assert!(!m.add("a", " ui  uses services. ", "manual"));
        assert!(m.add("B", "Other fact", "manual"));
        assert_eq!(m.context("A"), "- UI uses services");
        let report = m.consolidate();
        assert_eq!(report.removed_duplicates, 0);
        assert_eq!(report.removed_subsumed, 0);
        assert_eq!(m.facts.len(), 2);
    }

    #[test]
    fn consolidates_subsumed_and_orders_categories() {
        let mut m = Memory::default();
        assert!(m.add_with_category(
            "ND",
            "Windows app uses egui for UI",
            "manual",
            "architecture"
        ));
        assert!(m.add_with_category(
            "ND",
            "Windows app uses egui for UI with a floating orb",
            "manual",
            "architecture"
        ));
        assert!(m.add_with_category("ND", "Run offline tests", "manual", "workflow"));
        let report = m.consolidate();
        assert_eq!(report.removed_subsumed, 1);
        assert_eq!(report.total_remaining, 2);
        let ctx = m.context("ND");
        let arch_pos = ctx.find("[architecture]").unwrap();
        let wf_pos = ctx.find("[workflow]").unwrap();
        assert!(arch_pos < wf_pos);
    }
}

#[cfg(test)]
mod routine_tests {
    use super::*;
    #[test]
    fn saves_and_finds_multi_step_sequences() {
        let mut m = Memory::default();
        let steps = vec!["open project".to_owned(), "open file README.md".to_owned()];
        assert!(m.save_sequence("Morning Setup", &steps));
        assert!(!m.save_sequence("", &steps));
        assert!(!m.save_sequence("run morning setup", &steps));
        assert_eq!(m.find_sequence("morning setup").unwrap().1, steps);
        assert_eq!(m.find_sequence("run morning setup").unwrap().0, "morning setup");
        assert!(m.remove_sequence("MORNING SETUP"));
        assert!(m.find_sequence("morning setup").is_none());
    }

    #[test]
    fn repeated_commands_are_project_scoped() {
        let mut m = Memory::default();
        m.record_routine("A", "Open Calculator", "calculator");
        assert_eq!(m.routine("A", "open calculator"), None);
        m.record_routine("A", " open  calculator ", "calculator");
        assert_eq!(m.routine("A", "OPEN CALCULATOR"), Some("calculator"));
        assert_eq!(m.routine("B", "open calculator"), None);
    }
}
