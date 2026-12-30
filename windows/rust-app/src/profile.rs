//! Personal profile details used to fill forms by voice. Stored locally in
//! `data/profile.json`; values are only typed into the active window when the
//! user asks to fill a form.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

/// Canonical profile fields and the phrases that map to them, in display order.
pub const FIELDS: &[(&str, &[&str])] = &[
    ("name", &["name", "full name", "fullname", "your name"]),
    ("first name", &["first name", "firstname", "given name", "forename"]),
    ("last name", &["last name", "lastname", "surname", "family name"]),
    ("email", &["email", "e mail", "email address"]),
    (
        "phone",
        &[
            "phone",
            "phone number",
            "mobile",
            "mobile number",
            "cell",
            "cell phone",
            "telephone",
            "telephone number",
        ],
    ),
    (
        "address",
        &[
            "address",
            "street address",
            "street",
            "home address",
            "address line 1",
        ],
    ),
    ("city", &["city", "town"]),
    ("state", &["state", "province", "region", "county"]),
    (
        "postal code",
        &["postal code", "post code", "postcode", "zip", "zip code"],
    ),
    ("country", &["country"]),
    (
        "company",
        &["company", "company name", "organisation", "organization", "employer", "workplace"],
    ),
    ("job title", &["job title", "occupation", "role"]),
    (
        "date of birth",
        &["date of birth", "birth date", "birthday", "dob"],
    ),
    ("website", &["website", "web site", "homepage", "portfolio url"]),
];

const MAX_VALUE_CHARS: usize = 300;
const MAX_FIELD_CHARS: usize = 40;
const MAX_FIELDS: usize = 40;
const MAX_FILL_FIELDS: usize = 60;

/// Lowercase words joined by single spaces: "E-mail Address!" -> "e mail address".
pub fn normalized_words(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Maps a spoken or typed field phrase to its canonical profile field name.
/// Known fields use the canonical spelling; unknown phrases become a lowercase
/// custom field name (up to 3 words) so extra details can be stored too.
pub fn canonical_field(raw: &str) -> Option<String> {
    let n = normalized_words(raw);
    let n = n.strip_prefix("my ").unwrap_or(&n).to_owned();
    if n.is_empty() {
        return None;
    }
    for (canonical, synonyms) in FIELDS {
        if *canonical == n || synonyms.contains(&n.as_str()) {
            return Some((*canonical).to_owned());
        }
    }
    let words: Vec<&str> = n.split(' ').collect();
    if words.len() > 3 || n.chars().count() > MAX_FIELD_CHARS {
        return None;
    }
    Some(n)
}

/// One fillable field reported by UI Automation.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FormField {
    pub index: u32,
    /// Combined label text (name, help text, automation id and nearby label).
    #[serde(default)]
    pub hint: String,
    /// Current text in the field, used to avoid overwriting unless asked.
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub role: String,
}

/// One profile keyword and the value to type when a form label contains it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormHint {
    /// Normalized phrase that must appear in the field label as whole words.
    pub keyword: String,
    /// Canonical profile field this hint comes from.
    pub label: String,
    pub value: String,
}

/// Result of matching a profile against the active window's fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FillPlan {
    /// (field index, value to type, profile field label)
    pub assignments: Vec<(u32, String, String)>,
    /// Labels of matching fields that already contain text and were skipped.
    pub skipped: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Profile {
    pub fields: BTreeMap<String, String>,
}

fn clean_value(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .trim_end_matches([',', ';'])
        .trim()
        .chars()
        .take(MAX_VALUE_CHARS)
        .collect()
}

impl Profile {
    pub fn load(path: &Path) -> Self {
        let mut profile: Profile = fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        profile.fields.retain(|k, v| !k.trim().is_empty() && !v.trim().is_empty());
        profile
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, bytes).map_err(|e| e.to_string())
    }
    pub fn is_empty(&self) -> bool {
        self.fields.values().all(|v| v.trim().is_empty())
    }
    /// Field names in display order: canonical fields first, then custom fields.
    pub fn ordered_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = FIELDS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .filter(|k| self.fields.contains_key(k))
            .collect();
        for key in self.fields.keys() {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        keys
    }
    /// Sets a profile field from a spoken or typed phrase. Returns the canonical name.
    pub fn set(&mut self, field: &str, value: &str) -> Result<String, String> {
        let canonical =
            canonical_field(field).ok_or("Name the detail to remember, e.g. “my email”.")?;
        let value = clean_value(value);
        if value.is_empty() {
            return Err("Say what to store after “is”.".into());
        }
        if !self.fields.contains_key(&canonical) && self.fields.len() >= MAX_FIELDS {
            return Err("The personal profile already has 40 fields. Remove one first.".into());
        }
        self.fields.insert(canonical.clone(), value);
        Ok(canonical)
    }
    /// Removes a profile field (known or custom). Returns the canonical name removed.
    pub fn remove(&mut self, field: &str) -> Option<String> {
        let canonical = canonical_field(field)?;
        if self.fields.remove(&canonical).is_some() {
            return Some(canonical);
        }
        // Remove a derived field when only the full name is stored.
        if matches!(canonical.as_str(), "first name" | "last name") && self.fields.contains_key("name") {
            return Some(canonical);
        }
        None
    }
    fn stored(&self, key: &str) -> Option<String> {
        self.fields
            .get(key)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    }
    /// Resolves a field, deriving first/last name from a stored full name and
    /// vice versa so common form layouts still match.
    pub fn resolved(&self, field: &str) -> Option<String> {
        let canonical = canonical_field(field)?;
        match canonical.as_str() {
            "first name" => self.stored("first name").or_else(|| {
                let full = self.stored("name")?;
                let mut words = full.split_whitespace();
                let first = words.next()?.trim_matches([',', '.']).to_owned();
                (!first.is_empty()).then_some(first)
            }),
            "last name" => self.stored("last name").or_else(|| {
                let full = self.stored("name")?;
                let words: Vec<&str> = full.split_whitespace().collect();
                (words.len() > 1).then(|| words[words.len() - 1].to_owned())
            }),
            "name" => self.stored("name").or_else(|| {
                match (self.stored("first name"), self.stored("last name")) {
                    (Some(first), Some(last)) => Some(format!("{first} {last}")),
                    (Some(first), None) => Some(first),
                    (None, Some(last)) => Some(last),
                    (None, None) => None,
                }
            }),
            _ => self.stored(&canonical),
        }
    }
    /// Profile keywords for form labels, most specific (longest) first.
    pub fn form_hints(&self) -> Vec<FormHint> {
        let mut hints = Vec::new();
        for (canonical, synonyms) in FIELDS {
            let Some(value) = self.resolved(canonical) else {
                continue;
            };
            for keyword in std::iter::once(*canonical).chain(synonyms.iter().copied()) {
                let keyword = normalized_words(keyword);
                if keyword.chars().count() < 2 {
                    continue;
                }
                hints.push(FormHint {
                    keyword,
                    label: (*canonical).to_owned(),
                    value: value.clone(),
                });
            }
        }
        hints.sort_by(|a, b| {
            b.keyword
                .chars()
                .count()
                .cmp(&a.keyword.chars().count())
                .then_with(|| a.keyword.cmp(&b.keyword))
        });
        hints.dedup_by(|a, b| a.keyword == b.keyword && a.label == b.label);
        hints
    }
    /// Matches the profile against the window's form fields and decides what to type.
    pub fn plan_fill(&self, fields: &[FormField], overwrite: bool) -> FillPlan {
        let hints = self.form_hints();
        let mut plan = FillPlan::default();
        for field in fields.iter().take(MAX_FILL_FIELDS) {
            let label = normalized_words(&field.hint);
            if label.is_empty() {
                continue;
            }
            if is_ignored_label(&label) {
                continue;
            }
            let padded = format!(" {label} ");
            let Some(hint) = hints
                .iter()
                .find(|h| padded.contains(&format!(" {} ", h.keyword)))
            else {
                continue;
            };
            if plan.assignments.iter().any(|(index, _, _)| *index == field.index) {
                continue;
            }
            if !overwrite && !field.value.trim().is_empty() {
                plan.skipped.push(hint.label.clone());
                continue;
            }
            plan.assignments.push((field.index, hint.value.clone(), hint.label.clone()));
        }
        plan
    }
    /// Masks a value for compact status messages, e.g. "j•••@example.com".
    pub fn mask(value: &str) -> String {
        let chars: Vec<char> = value.chars().collect();
        if chars.len() <= 4 {
            return "*".repeat(chars.len());
        }
        if let Some(at) = value.find('@') {
            let local: Vec<char> = value[..at].chars().collect();
            let first = local.first().copied().unwrap_or('*');
            return format!("{first}•••{}", &value[at..]);
        }
        let first: String = chars.iter().take(1).collect();
        let last: String = chars.iter().rev().take(1).collect();
        format!("{first}•••{last}")
    }
}

/// Labels that should never receive personal profile values (searches, passwords,
/// second address lines, username fields, comments, and similar).
fn is_ignored_label(label: &str) -> bool {
    let padded = format!(" {label} ");
    let ignored = [
        "search",
        "password",
        "passcode",
        "captcha",
        "verification",
        "verify",
        "otp",
        "one time",
        "security code",
        "promo",
        "coupon",
        "gift card",
        "credit card",
        "card number",
        "cvv",
        "cvc",
        "expiry",
        "user name",
        "username",
        "login",
        "sign in",
        "nick name",
        "nickname",
        "middle name",
        "middle initial",
        "address line 2",
        "address 2",
        "apartment",
        "suite",
        "unit",
        "apt",
        "country code",
        "dial code",
        "phone extension",
        "extension",
        "quantity",
        "promo code",
        "discount",
        "comment",
        "comments",
        "message",
        "subject",
        "note",
        "notes",
        "description",
        "reason",
        "about",
    ];
    ignored.iter().any(|word| padded.contains(&format!(" {word} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_fields_and_derives_names() {
        assert_eq!(canonical_field("E-mail").as_deref(), Some("email"));
        assert_eq!(canonical_field("Email address!").as_deref(), Some("email"));
        assert_eq!(canonical_field("zip code").as_deref(), Some("postal code"));
        assert_eq!(canonical_field("surname").as_deref(), Some("last name"));
        assert_eq!(canonical_field("passport number").as_deref(), Some("passport number"));
        assert_eq!(canonical_field("   "), None);
        let mut p = Profile::default();
        assert_eq!(p.set("my email", "john@example.com").unwrap(), "email");
        assert_eq!(p.resolved("email").as_deref(), Some("john@example.com"));
        assert_eq!(p.set("full name", "John Smith").unwrap(), "name");
        assert_eq!(p.resolved("first name").as_deref(), Some("John"));
        assert_eq!(p.resolved("last name").as_deref(), Some("Smith"));
        let mut q = Profile::default();
        q.set("first name", "Ada").unwrap();
        q.set("last name", "Lovelace").unwrap();
        assert_eq!(q.resolved("name").as_deref(), Some("Ada Lovelace"));
        assert_eq!(q.remove("surname").as_deref(), Some("last name"));
        assert_eq!(q.resolved("name").as_deref(), Some("Ada"));
        assert_eq!(p.remove("email").as_deref(), Some("email"));
        assert!(p.remove("email").is_none());
        assert!(Profile::default().set("email", "   ").is_err());
    }

    #[test]
    fn saves_and_loads_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let mut p = Profile::default();
        p.set("email", "john@example.com").unwrap();
        p.set("phone", "555 0100").unwrap();
        p.set("favourite colour", "green").unwrap();
        p.save(&path).unwrap();
        let loaded = Profile::load(&path);
        assert_eq!(loaded.resolved("email").as_deref(), Some("john@example.com"));
        assert_eq!(loaded.resolved("favourite colour").as_deref(), Some("green"));
        assert_eq!(loaded.ordered_keys(), vec!["email", "phone", "favourite colour"]);
    }

    #[test]
    fn plans_form_fill_without_overwriting() {
        let mut p = Profile::default();
        p.set("name", "John Smith").unwrap();
        p.set("email", "john@example.com").unwrap();
        p.set("phone", "5550100").unwrap();
        p.set("company", "Acme Ltd").unwrap();
        let fields = vec![
            FormField { index: 0, hint: "First name".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 1, hint: "Last name".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 2, hint: "Email address".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 3, hint: "Company name".into(), value: "Old Co".into(), role: "Edit".into() },
            FormField { index: 4, hint: "Search".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 5, hint: "User name".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 6, hint: "Address line 2".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 7, hint: "Mobile phone number".into(), value: String::new(), role: "Edit".into() },
            FormField { index: 8, hint: "Message".into(), value: String::new(), role: "Edit".into() },
        ];
        let plan = p.plan_fill(&fields, false);
        assert_eq!(
            plan.assignments,
            vec![
                (0, "John".to_owned(), "first name".to_owned()),
                (1, "Smith".to_owned(), "last name".to_owned()),
                (2, "john@example.com".to_owned(), "email".to_owned()),
                (7, "5550100".to_owned(), "phone".to_owned()),
            ]
        );
        assert_eq!(plan.skipped, vec!["company".to_owned()]);
        let overwrite = p.plan_fill(&fields, true);
        assert!(overwrite.assignments.iter().any(|(i, v, _)| *i == 3 && v == "Acme Ltd"));
        assert!(overwrite.skipped.is_empty());
        assert_eq!(Profile::mask("john@example.com"), "j•••@example.com");
    }
}
