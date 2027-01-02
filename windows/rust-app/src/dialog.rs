//! Spoken dialogue rules: stopping speech, yes/no answers, and follow-up questions such as
//! "close it". Pure text handling, so it is tested without a microphone or a model.

/// A question the app is waiting to have answered, such as "Which app should I close?".
#[derive(Clone, Debug, PartialEq)]
pub struct Clarify {
    pub verb: String,
}

/// Verbs that need a target window or app.
const TARGET_VERBS: &[&str] = &["close", "focus", "minimize", "maximize", "switch to"];
/// Words that stand in for the last target, as in "close it".
const REFERENTS: &[&str] = &["it", "that", "this"];
const STOP_WORDS: &[&str] = &[
    "stop",
    "be quiet",
    "quiet",
    "cancel",
    "cancel that",
    "never mind",
    "nevermind",
];
const YES_WORDS: &[&str] = &[
    "yes",
    "yeah",
    "yep",
    "yes please",
    "confirm",
    "do it",
    "go ahead",
    "ok",
    "okay",
    "sure",
];
const NO_WORDS: &[&str] = &["no", "nope", "no thanks", "don't", "do not"];

/// "stop", "be quiet", "cancel": quiets a reply, or drops a pending question or confirmation.
pub fn is_stop(cleaned: &str) -> bool {
    STOP_WORDS.contains(&cleaned)
}

pub fn is_yes(cleaned: &str) -> bool {
    YES_WORDS.contains(&cleaned)
}

pub fn is_no(cleaned: &str) -> bool {
    NO_WORDS.contains(&cleaned)
}

/// A bare target verb such as "close", which needs the user to name the target.
pub fn bare_verb(cleaned: &str) -> Option<&'static str> {
    TARGET_VERBS.iter().copied().find(|verb| *verb == cleaned)
}

/// "close it", "minimize that": the verb, when the object is a pronoun for the last target.
pub fn referent_verb(cleaned: &str) -> Option<&'static str> {
    TARGET_VERBS.iter().copied().find(|verb| {
        cleaned
            .strip_prefix(verb)
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|object| REFERENTS.contains(&object))
    })
}

/// The question asked when a target is needed.
pub fn question(verb: &str) -> String {
    format!("Which app should I {verb}?")
}

/// A verb with its object, e.g. "close" + "Notepad" → "close Notepad".
pub fn complete(verb: &str, object: &str) -> String {
    format!("{verb} {object}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_yes_and_no_words_are_recognised() {
        assert!(is_stop("cancel"));
        assert!(is_yes("yes please"));
        assert!(is_no("no thanks"));
        assert!(!is_stop("stop listening"));
        assert!(!is_yes("yes notepad"));
    }

    #[test]
    fn pronoun_follow_ups_name_their_verb() {
        assert_eq!(referent_verb("close it"), Some("close"));
        assert_eq!(referent_verb("switch to that"), Some("switch to"));
        assert_eq!(referent_verb("open it"), None);
        assert_eq!(referent_verb("close chrome"), None);
    }

    #[test]
    fn bare_verbs_need_a_target() {
        assert_eq!(bare_verb("close"), Some("close"));
        assert_eq!(bare_verb("close chrome"), None);
    }

    #[test]
    fn answers_complete_the_command() {
        assert_eq!(complete("close", "Notepad"), "close Notepad");
        assert_eq!(question("close"), "Which app should I close?");
    }

}
