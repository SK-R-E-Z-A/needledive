use crate::cactus;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Case {
    text: String,
    kind: String,
    argument: Option<String>,
    /// Expected step kinds/arguments when `kind` is `chain`.
    #[serde(default)]
    steps: Option<Vec<Step>>,
}

#[derive(Deserialize)]
struct Step {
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

fn arg_matches(expected: &Option<String>, actual: Option<&str>) -> bool {
    expected
        .as_ref()
        .is_none_or(|e| actual.is_some_and(|a| normalized(a) == normalized(e)))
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
            Ok(Some(cactus::Proposal::Chain(steps))) if case.steps.is_some() => {
                let expected = case.steps.as_ref().unwrap();
                let ok = steps.len() == expected.len()
                    && steps.iter().zip(expected).all(|(actual, exp)| {
                        actual.kind() == exp.kind && arg_matches(&exp.argument, actual.argument())
                    });
                if ok {
                    passed += 1;
                } else {
                    let got: Vec<(String, Option<String>)> = steps
                        .iter()
                        .map(|s| (s.kind().to_owned(), s.argument().map(str::to_owned)))
                        .collect();
                    println!(
                        "FAIL {:?}: expected chain {:?}, got {:?}",
                        case.text,
                        expected
                            .iter()
                            .map(|s| (s.kind.clone(), s.argument.clone()))
                            .collect::<Vec<_>>(),
                        got
                    );
                }
                continue;
            }
            Ok(Some(p)) => (p.kind().to_owned(), p.argument().map(str::to_owned)),
            Ok(None) => ("none".into(), None),
            Err(e) => {
                eprintln!("ERROR {}: {e}", case.text);
                continue;
            }
        };
        if kind == case.kind && arg_matches(&case.argument, argument.as_deref()) {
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