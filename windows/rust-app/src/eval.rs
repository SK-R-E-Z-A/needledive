use crate::cactus;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Case {
    text: String,
    kind: String,
    argument: Option<String>,
}

fn normalized(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub fn run() -> Result<bool, String> {
    let root = std::env::var_os("NEEDLEDIVE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("data"));
    let engine = cactus::defaults(&root);
    let cases: Vec<Case> = serde_json::from_str(include_str!("../assets/command-eval.json"))
        .map_err(|e| e.to_string())?;
    let total = cases.len();
    let mut passed = 0;
    for case in cases {
        let proposal = engine.propose(&case.text, "Project: evaluation");
        let (kind, argument) = match proposal {
            Ok(Some(p)) => (p.kind().to_owned(), p.argument().map(str::to_owned)),
            Ok(None) => ("none".into(), None),
            Err(e) => {
                eprintln!("ERROR {}: {e}", case.text);
                continue;
            }
        };
        let arg_ok = case.argument.as_ref().is_none_or(|expected| {
            argument
                .as_ref()
                .is_some_and(|actual| normalized(actual) == normalized(expected))
        });
        if kind == case.kind && arg_ok {
            passed += 1;
        } else {
            println!(
                "FAIL {:?}: expected {} {:?}, got {} {:?}",
                case.text, case.kind, case.argument, kind, argument
            );
        }
    }
    println!(
        "Command evaluation: {passed}/{total} passed ({:.1}%). No actions were executed.",
        100.0 * passed as f64 / total as f64
    );
    Ok(passed == total)
}
