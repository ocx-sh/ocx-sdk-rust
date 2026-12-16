//! Keeps the troubleshooting pages in step with the messages the crate prints.
//!
//! `Error` and `bootstrap::Error` are `#[non_exhaustive]` and most variants cannot be built outside the crate, so the
//! test reads the format strings from the two `Display` impls. Every entry on a troubleshooting page carries a marker
//! `<!-- error: bootstrap::Error::Cache -->` right under its heading. A variant needs a marked entry, a marker needs
//! a variant, and each entry must quote every fixed run of its variant's messages, in order. The reason texts of
//! `bootstrap::Error::Cache` come from `src/bootstrap/cache.rs`; each one must be quoted by a cache entry.
#![expect(
    clippy::expect_used,
    reason = "helpers outside `#[test]` fns, where `allow-expect-in-tests` does not reach"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const SOURCES: [(&str, &str, &str); 2] = [
    (
        "Error",
        "src/generated/runtime.rs",
        "impl std::fmt::Display for Error {",
    ),
    (
        "bootstrap::Error",
        "src/bootstrap/error.rs",
        "impl fmt::Display for Error {",
    ),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).expect("a crate source file")
}

/// Every line of `text` after the first that equals `start` and before the next line that equals `end`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    text.lines()
        .skip_while(|line| line.trim_end() != start)
        .skip(1)
        .take_while(|line| line.trim_end() != end)
        .collect()
}

/// The variant names of `pub enum Error { ... }`: the capitalised words that open a line at one indent step.
fn variants_of(source: &str) -> BTreeSet<String> {
    between(source, "pub enum Error {", "}")
        .into_iter()
        .filter_map(|line| {
            let name = line.strip_prefix("    ")?;
            let word: String = name.chars().take_while(|c| c.is_alphanumeric()).collect();
            (name.starts_with(|c: char| c.is_ascii_uppercase()) && !word.is_empty()).then_some(word)
        })
        .collect()
}

/// The string literals of a source line, unescaped, with the `\`-newline continuations of `text` already joined.
fn literals(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut literal = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => literal.push('\n'),
                    Some('\\') => literal.push('\\'),
                    Some('"') => literal.push('"'),
                    Some('\n') => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                    other => literal.extend(other),
                },
                c => literal.push(c),
            }
        }
        found.push(literal);
    }
    found
}

/// The runs of `format` between its `{...}` placeholders, trimmed of spaces and backticks at both ends; runs without a
/// letter are dropped.
fn fixed_words(format: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut current = String::new();
    let mut depth = 0_u32;
    for c in format.chars() {
        match c {
            '{' => {
                depth += 1;
                if depth == 1 {
                    runs.push(std::mem::take(&mut current));
                }
            }
            '}' if depth > 0 => depth -= 1,
            c if depth == 0 => current.push(c),
            _ => {}
        }
    }
    runs.push(current);
    runs.into_iter()
        .map(|run| run.split_whitespace().collect::<Vec<_>>().join(" "))
        .map(|run| run.trim_matches('`').trim().to_owned())
        .filter(|run| run.chars().any(char::is_alphabetic))
        .collect()
}

/// The fixed runs of each string literal of each variant's `Display` arms, keyed by variant name. A literal belongs to
/// the last `Self::Name` before it; a literal without a fixed run is left out.
fn messages(source: &str, display: &str) -> BTreeMap<String, Vec<Vec<String>>> {
    let body = between(source, display, "}").join("\n");
    let mut by_variant: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    let mut current = String::new();
    let mut rest = body.as_str();
    while let Some(at) = rest.find(['"', 'S']) {
        rest = rest.split_at(at).1;
        if let Some(after) = rest.strip_prefix("Self::") {
            current = after.chars().take_while(|c| c.is_alphanumeric()).collect();
            rest = after;
        } else if rest.starts_with('"') {
            let end = closing(rest);
            let (text, after) = rest.split_at(end);
            for literal in literals(text) {
                let runs = fixed_words(&literal);
                if !runs.is_empty() {
                    by_variant.entry(current.clone()).or_default().push(runs);
                }
            }
            rest = after;
        } else {
            rest = rest.split_at(1).1;
        }
    }
    by_variant
}

/// The byte length of the string literal that opens `text`, closing quote included.
fn closing(text: &str) -> usize {
    let mut escaped = false;
    for (index, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return index + 1,
            _ => {}
        }
    }
    text.len()
}

/// How a reason expression that is not a literal or a `format!` is followed by hand.
enum Follow {
    /// Every call `name(<argument>)` in the file passes the reason as its argument.
    Calls(&'static str),
    /// The string literals in the body of `fn name` are reasons too.
    Returns(&'static str),
}

/// The reasons the parser cannot read in place, each followed by hand: the file, the expression as the source spells
/// it with its whitespace collapsed, and where the text comes from. An entry that matches no construction fails the
/// test, so the list cannot go stale.
const FOLLOWED: [(&str, &str, Follow); 3] = [
    // `prepare_as` builds the error inside the closure `unusable(reason)`; each call passes a literal or `format!`.
    ("cache.rs", "reason", Follow::Calls("unusable")),
    // `check_directory` builds the error inside the closure `refuse(reason)`; each call passes a literal.
    ("cache.rs", "reason.to_owned()", Follow::Calls("refuse")),
    // `check_root` appends a fixed suffix to what `root_problem` returns; those literals are reasons as well.
    (
        "cache.rs",
        "format!(\"{why}; choose a private directory with `with_cache_dir`\")",
        Follow::Returns("root_problem"),
    ),
];

/// The production code of a source file: comment lines are dropped, a `#[cfg(test)]` declaration that ends in `;` is
/// skipped, and a `#[cfg(test)]` block ends the file.
fn production_code(source: &str) -> String {
    let lines: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let mut kept = Vec::new();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        if line.trim() != "#[cfg(test)]" {
            kept.push(*line);
            at += 1;
            continue;
        }
        // The item the attributes belong to: a declaration ending in `;` is skipped, a block ends the file.
        let rest = lines.get(at..).unwrap_or_default();
        let item = rest.iter().position(|line| !line.trim_start().starts_with("#["));
        match item {
            Some(offset) if rest.get(offset).is_some_and(|line| line.trim_end().ends_with(';')) => at += offset + 1,
            _ => break,
        }
    }
    kept.join("\n")
}

/// The index of the bracket that closes the one at `open` in `text`, skipping string literals.
fn matching(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0_u32;
    let mut at = open;
    while let Some(rest) = text.get(at..) {
        let c = rest.chars().next()?;
        match c {
            '"' => {
                at += closing(rest);
                continue;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
        at += c.len_utf8();
    }
    None
}

/// The top-level, comma-separated parts of `text`.
fn fields(text: &str) -> Vec<&str> {
    let (mut parts, mut start, mut depth, mut at) = (Vec::new(), 0, 0_u32, 0);
    while let Some(rest) = text.get(at..) {
        let Some(c) = rest.chars().next() else { break };
        match c {
            '"' => {
                at += closing(rest);
                continue;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(text.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
        at += c.len_utf8();
    }
    parts.push(text.get(start..).unwrap_or_default());
    parts
}

/// The fixed runs of a reason expression that is `"literal"`, `"literal".to_owned()` or `format!("literal", ..)`.
/// `None` for any other expression, and for a literal without text.
fn classify(expression: &str) -> Option<Vec<String>> {
    let expression = expression.trim();
    let quoted = if let Some(inner) = expression.strip_prefix("format!(") {
        let inner = inner.trim_start();
        let (quoted, rest) = inner.split_at_checked(closing(inner))?;
        rest.trim_start().starts_with([',', ')']).then_some(quoted)?
    } else {
        let (quoted, rest) = expression.split_at_checked(closing(expression))?;
        matches!(rest.trim(), "" | ".to_owned()").then_some(quoted)?
    };
    if !quoted.starts_with('"') || !quoted.ends_with('"') {
        return None;
    }
    let runs = fixed_words(&literals(quoted).into_iter().next()?);
    (!runs.is_empty()).then_some(runs)
}

/// The reason texts `bootstrap::Error::Cache` carries, from every `Error::Cache { .. }` construction in the
/// production code of the `files` (name and source), as the runs of fixed text around its fields; and what could not
/// be read. A `reason` that is not a literal or a `format!` is a problem unless [`FOLLOWED`] names it.
fn cache_reasons(files: &[(String, String)]) -> (Vec<Vec<String>>, Vec<String>) {
    let (mut reasons, mut problems) = (Vec::new(), Vec::new());
    let mut used = BTreeSet::new();
    for (name, source) in files {
        let code = production_code(source);
        for (at, _) in code.match_indices("Error::Cache") {
            let after = code.get(at + "Error::Cache".len()..).unwrap_or_default().trim_start();
            if !after.starts_with('{') {
                continue;
            }
            let open = code.len() - after.len();
            let Some(close) = matching(&code, open) else {
                problems.push(format!("{name}: an `Error::Cache {{` is never closed"));
                continue;
            };
            let body = code.get(open + 1..close).unwrap_or_default();
            let expression = fields(body).into_iter().map(str::trim).find_map(|field| {
                field
                    .strip_prefix("reason:")
                    .map(str::trim)
                    .or_else(|| (field == "reason").then_some(field))
            });
            let Some(expression) = expression else {
                problems.push(format!("{name}: an `Error::Cache` construction has no `reason`"));
                continue;
            };
            let collapsed = expression.split_whitespace().collect::<Vec<_>>().join(" ");
            let followed = FOLLOWED
                .iter()
                .find(|(file, spelled, _)| name == file && *spelled == collapsed);
            let read = classify(expression);
            match (&read, followed) {
                (Some(runs), _) => reasons.push(runs.clone()),
                (None, None) => problems.push(format!(
                    "{name}: cannot read the cache reason `{collapsed}`; pass a literal or `format!`, or list it in FOLLOWED"
                )),
                (None, Some(_)) => {}
            }
            if let Some((file, spelled, follow)) = followed {
                used.insert((*file, *spelled));
                let found = match follow {
                    Follow::Calls(callee) => calls(&code, callee),
                    Follow::Returns(function) => returns(&code, function),
                };
                if found.is_empty() {
                    problems.push(format!("{name}: FOLLOWED `{collapsed}` found no reason text"));
                }
                for text in found {
                    match text {
                        Some(runs) => reasons.push(runs),
                        None => problems.push(format!(
                            "{name}: a reason that `{}` supplies is not a literal or `format!`",
                            callee_of(follow)
                        )),
                    }
                }
            }
        }
    }
    for (file, spelled, _) in &FOLLOWED {
        let read = files.iter().any(|(name, _)| name == file);
        if read && !used.contains(&(*file, *spelled)) {
            problems.push(format!(
                "FOLLOWED names `{spelled}` in {file}, which no construction uses"
            ));
        }
    }
    (reasons, problems)
}

/// The name a [`Follow`] entry follows.
fn callee_of(follow: &Follow) -> &'static str {
    match follow {
        Follow::Calls(name) | Follow::Returns(name) => name,
    }
}

/// The fixed runs of the argument of each call `callee(..)` in `code`; `None` for an argument that is not readable.
fn calls(code: &str, callee: &str) -> Vec<Option<Vec<String>>> {
    let needle = format!("{callee}(");
    code.match_indices(&needle)
        .filter(|(at, _)| {
            code.get(..*at)
                .and_then(|before| before.chars().next_back())
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
        })
        .filter_map(|(at, _)| {
            let open = at + callee.len();
            let close = matching(code, open)?;
            Some(classify(code.get(open + 1..close)?.trim_end().trim_end_matches(',')))
        })
        .collect()
}

/// The fixed runs of each string literal in the body of `fn function` in `code`.
fn returns(code: &str, function: &str) -> Vec<Option<Vec<String>>> {
    let Some(at) = code.find(&format!("fn {function}(")) else {
        return Vec::new();
    };
    let rest = code.get(at..).unwrap_or_default();
    let Some(open) = rest.find(" {").map(|index| index + 1) else {
        return Vec::new();
    };
    let Some(close) = matching(rest, open) else {
        return Vec::new();
    };
    literals(rest.get(open..=close).unwrap_or_default())
        .iter()
        .map(|literal| Some(fixed_words(literal)).filter(|runs| !runs.is_empty()))
        .collect()
}

/// Every non-test source file below `src/bootstrap/`, as its file name and text.
fn bootstrap_sources() -> Vec<(String, String)> {
    fn walk(directory: &std::path::Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(directory).expect("a source directory").flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                walk(&path, found);
            } else if name.ends_with(".rs") && !name.starts_with("tests_") {
                found.push((name, std::fs::read_to_string(&path).expect("a crate source file")));
            }
        }
    }
    let mut found = Vec::new();
    walk(&root().join("src/bootstrap"), &mut found);
    found
}

/// A run shorter than this never decides alone; it must sit next to a longer run.
const SHORT: usize = 10;
/// How far, in characters, a short run may sit from the longer run it joins.
const WINDOW: usize = 40;

/// The last `count` characters of `text`.
fn tail(text: &str, count: usize) -> &str {
    let skip = text.chars().count().saturating_sub(count);
    text.char_indices()
        .nth(skip)
        .and_then(|(index, _)| text.get(index..))
        .unwrap_or_default()
}

/// Whether each word of `words` appears in `window`, in order.
fn words_in_order(window: &str, words: &[&str]) -> bool {
    words
        .iter()
        .try_fold(0, |from, word| {
            let index = window.get(from..)?.find(word)?;
            Some(from + index + word.len())
        })
        .is_some()
}

/// Whether the `runs` of one message appear in `text` in order. A short run is not searched on its own: it must lie
/// within [`WINDOW`] characters before the next long run, or after the last long run when none follows. `Err` names
/// the run that failed, or says that no run was long enough to decide.
fn holds(text: &str, runs: &[String]) -> Result<(), String> {
    let (mut rest, mut short): (&str, Vec<&str>) = (text, Vec::new());
    let mut any_long = false;
    for run in runs {
        if run.len() < SHORT {
            short.push(run);
            continue;
        }
        any_long = true;
        let found = rest.match_indices(run.as_str()).map(|(index, _)| index).find(|&index| {
            let before = rest.get(..index).unwrap_or_default();
            words_in_order(tail(before, WINDOW), &short)
        });
        let Some(index) = found else {
            return Err(run.clone());
        };
        rest = rest.get(index + run.len()..).unwrap_or_default();
        short.clear();
    }
    if !any_long {
        return Err(format!("no run of {SHORT} characters or more in {runs:?}"));
    }
    let after: String = rest.chars().take(WINDOW).collect();
    if words_in_order(&after, &short) {
        Ok(())
    } else {
        Err(short.join(" "))
    }
}

/// One `## ` section of a troubleshooting page: where it is, the variant its marker names, its whitespace-collapsed text.
struct Entry {
    place: String,
    marker: Option<String>,
    text: String,
}

/// The `## Error` sections of one page. A marker is the first non-blank line under the heading.
fn entries(page: &str, name: &str) -> Vec<Entry> {
    let mut sections: Vec<Vec<&str>> = Vec::new();
    let mut fenced = false;
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if line.starts_with("## ") && !fenced {
            sections.push(Vec::new());
        }
        if let Some(section) = sections.last_mut() {
            section.push(line);
        }
    }
    sections
        .into_iter()
        .filter_map(|section| {
            let heading = section.first().copied().filter(|line| line.starts_with("## Error"))?;
            let first = section.iter().skip(1).find(|line| !line.trim().is_empty()).copied();
            let marker = first
                .and_then(|line| line.trim().strip_prefix("<!-- error:"))
                .and_then(|line| line.strip_suffix("-->"))
                .map(|variant| variant.trim().to_owned());
            Some(Entry {
                place: format!("{name}: {heading}"),
                marker,
                text: section.join("\n").split_whitespace().collect::<Vec<_>>().join(" "),
            })
        })
        .collect()
}

fn troubleshooting() -> Vec<Entry> {
    let dir = root().join("docs/guide/troubleshooting");
    let mut found = Vec::new();
    for file in std::fs::read_dir(&dir)
        .expect("the troubleshooting directory")
        .flatten()
    {
        let path = file.path();
        if path.extension().is_some_and(|extension| extension == "md") {
            let page = std::fs::read_to_string(&path).expect("a docs page");
            found.extend(entries(&page, &file.file_name().to_string_lossy()));
        }
    }
    found
}

/// Everything wrong between the entries, the variants `declared` and the `messages` of each: a variant without an
/// entry, a marker without a variant, an entry without a marker, an entry that holds none of its variant's messages,
/// and a message no entry of its variant holds. `reasons` are the cache reasons that a `bootstrap::Error::Cache`
/// entry must quote.
fn check(entries: &[Entry], variants: &BTreeMap<String, Vec<Vec<String>>>, reasons: &[Vec<String>]) -> Vec<String> {
    let mut problems = Vec::new();
    for entry in entries {
        match &entry.marker {
            None => problems.push(format!(
                "{}: no `<!-- error: ... -->` marker under the heading",
                entry.place
            )),
            Some(marker) if !variants.contains_key(marker) => {
                problems.push(format!(
                    "{}: the marker names `{marker}`, which is not a variant",
                    entry.place
                ));
            }
            Some(_) => {}
        }
    }
    for (variant, arms) in variants {
        let own: Vec<&Entry> = entries
            .iter()
            .filter(|entry| entry.marker.as_deref() == Some(variant))
            .collect();
        if own.is_empty() {
            problems.push(format!("{variant}: no troubleshooting entry carries its marker"));
        }
        let mut messages: Vec<&Vec<String>> = arms.iter().collect();
        if variant == "bootstrap::Error::Cache" {
            messages.extend(reasons);
        }
        for runs in messages {
            let sought = if reasons.contains(runs) {
                "the cache reason"
            } else {
                "the message"
            };
            if !own.is_empty() && !own.iter().any(|entry| holds(&entry.text, runs).is_ok()) {
                let failed = own.iter().filter_map(|entry| holds(&entry.text, runs).err()).next();
                problems.push(format!(
                    "{variant}: no entry quotes {sought} {runs:?} in order; first miss: `{}`",
                    failed.unwrap_or_default()
                ));
            }
        }
        for entry in own {
            let quotes = arms.iter().any(|runs| holds(&entry.text, runs).is_ok());
            if !quotes {
                problems.push(format!("{}: holds no message of {variant}", entry.place));
            }
        }
    }
    problems
}

#[test]
fn every_variant_has_an_entry_that_quotes_its_messages_in_order() {
    let mut variants: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    let mut problems = Vec::new();
    for (label, file, display) in SOURCES {
        let source = read(file);
        let declared = variants_of(&source);
        let printed = messages(&source, display);
        assert!(
            declared.len() > 5,
            "{label}: found {declared:?} in {file}, the parser lost the enum"
        );
        for name in &declared {
            let arms: Vec<Vec<String>> = printed.get(name).cloned().unwrap_or_default();
            if arms.is_empty() {
                problems.push(format!(
                    "{label}::{name} has no fixed text in its Display arms ({file})"
                ));
            }
            variants.insert(format!("{label}::{name}"), arms);
        }
        for name in printed.keys().filter(|name| !declared.contains(*name)) {
            problems.push(format!(
                "{label}: Display names {name}, which is not a variant ({file})"
            ));
        }
    }
    let (reasons, unread) = cache_reasons(&bootstrap_sources());
    problems.extend(unread);
    assert!(
        reasons.len() >= 19,
        "found {} reasons {reasons:?} in src/bootstrap, the parser lost some",
        reasons.len()
    );
    problems.extend(check(&troubleshooting(), &variants, &reasons));
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_parser_splits_a_format_string_at_its_fields() {
    assert_eq!(
        fixed_words("ocx {command} exited with  status {status}: {x}"),
        ["ocx", "exited with status"]
    );
    assert_eq!(literals("write!(f, \"a \\\n    b {c}\")"), ["a b {c}"]);
}

#[test]
fn the_parser_reads_variants_and_arms() {
    let source = "pub enum Error {\n    /// doc\n    Alpha,\n    Beta {\n        field: u8,\n    },\n}\n\
                  impl fmt::Display for Error {\n    fn fmt() {\n        match self {\n            \
                  Self::Alpha => write!(f, \"alpha is {x}\"),\n            Self::Beta { field } => write!(f, \"beta {field} text\"),\n        }\n    }\n}\n";
    assert_eq!(
        variants_of(source),
        BTreeSet::from(["Alpha".to_owned(), "Beta".to_owned()])
    );
    let printed = messages(source, "impl fmt::Display for Error {");
    assert_eq!(printed["Alpha"], [["alpha is"]]);
    assert_eq!(printed["Beta"], [["beta", "text"]]);
}

fn runs(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_short_run_needs_a_long_neighbour_and_a_message_needs_a_long_run() {
    let text = "ocx <command> exited with status <n> and later words";
    assert!(holds(text, &runs(&["ocx", "exited with status"])).is_ok());
    assert!(holds(text, &runs(&["exited with status", "and"])).is_ok());
    // The short run exists on the page, but not next to its neighbour.
    let far = "ocx then a long stretch of other words that sits between them exited with status";
    assert_eq!(
        holds(far, &runs(&["ocx", "exited with status"])),
        Err("exited with status".to_owned())
    );
    // A short run alone never decides.
    assert!(holds(text, &runs(&["beta", "text"])).is_err());
    // A run that is gone, and runs out of order.
    assert!(holds(text, &runs(&["exited with status", "and later words and more"])).is_err());
    assert!(holds(text, &runs(&["and later words", "exited with status"])).is_err());
}

#[test]
fn an_entry_needs_a_marker_under_its_heading_and_a_variant() {
    let page = "# Page\n\n## Error: one {#one}\n\n<!-- error: Error::One -->\n\nbody text of the entry\n\n\
                ## Error: two {#two}\n\nbody\n\n## Error: three {#three}\n\n<!-- error: Error::Gone -->\n";
    let found = entries(page, "p.md");
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].marker.as_deref(), Some("Error::One"));
    assert_eq!(found[1].marker, None);
    let variants = BTreeMap::from([("Error::One".to_owned(), vec![runs(&["body text of the entry"])])]);
    let problems = check(&found, &variants, &[]);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().any(|problem| problem.contains("no `<!-- error")));
    assert!(problems.iter().any(|problem| problem.contains("`Error::Gone`")));
    let other = BTreeMap::from([("Error::Two".to_owned(), vec![runs(&["body text of the entry"])])]);
    assert!(
        check(&found[..1], &other, &[])
            .iter()
            .any(|problem| problem.contains("Error::Two"))
    );
}

#[test]
fn a_cache_reason_that_no_entry_quotes_fails() {
    let page = "## Error: cache {#c}\n\n<!-- error: Error::Cache -->\n\nthe cache root is not a directory\n";
    let variants = BTreeMap::from([(
        "bootstrap::Error::Cache".to_owned(),
        vec![runs(&["the cache root is not a directory"])],
    )]);
    let marked = page.replace("Error::Cache", "bootstrap::Error::Cache");
    let reasons = [
        runs(&["the cache root is not a directory"]),
        runs(&["another reason text that is not quoted"]),
    ];
    let problems = check(&entries(&marked, "p.md"), &variants, &reasons);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("another reason"));
}

fn file(name: &str, source: &str) -> Vec<(String, String)> {
    vec![(name.to_owned(), source.to_owned())]
}

#[test]
fn the_cache_reasons_are_the_reason_fields_of_every_error_cache_construction() {
    let source = "fn a() { Error::Cache { path, reason: \"first reason {x} here\".to_owned() } }\n\
                  // Error::Cache { reason: \"a comment text\" }\n\
                  fn b() { Error::Incompatible { reason: \"other variant text\" } }\n\
                  fn c() { Error::Cache {\n path: p(a, b),\n reason: format!(\"second reason text {}\", f(1, 2)),\n } }\n\
                  #[cfg(test)]\nmod t { Error::Cache { reason: \"test text here\" } }";
    let (reasons, problems) = cache_reasons(&file("x.rs", source));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        reasons,
        [runs(&["first reason", "here"]), runs(&["second reason text"])]
    );
}

#[test]
fn a_reason_that_is_not_a_literal_fails_instead_of_being_skipped() {
    for source in [
        "fn a() { Error::Cache { path, reason: some_variable } }",
        "fn a() { Error::Cache { path, reason } }",
        "fn a() { Error::Cache { path, reason: describe(&error) } }",
        "fn a() { Error::Cache { path, reason: format!(variable) } }",
        "fn a() { Error::Cache { path } }",
    ] {
        let (reasons, problems) = cache_reasons(&file("other.rs", source));
        assert!(reasons.is_empty(), "{source}");
        assert!(
            problems.iter().any(|problem| problem.starts_with("other.rs:")),
            "{source}: {problems:?}"
        );
    }
}

#[test]
fn test_declarations_do_not_end_the_production_code() {
    let source = "#[cfg(test)]\n#[path = \"x.rs\"]\nmod support;\n#[cfg(test)]\nmod tests_a;\nfn live() {}\n#[cfg(test)]\nmod tests {\n}\nfn gone() {}\n";
    let code = production_code(source);
    assert!(
        code.contains("fn live()") && !code.contains("fn gone()") && !code.contains("tests_a"),
        "{code}"
    );
}
