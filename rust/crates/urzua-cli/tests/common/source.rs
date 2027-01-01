//! Reading the engine's own source, for the tests that scan it.

#![allow(dead_code)]

/// `source` without its test code: every item that follows a `#[cfg(test)]`
/// attribute is removed (a `mod`'s braces to the matching one, any other item to
/// its `;` or its block), and so are `//` comments. Code after a test module is
/// kept, so a write placed after one is still seen.
pub fn production_code(source: &str) -> String {
    let source = source.replace("#[cfg(all(test, unix))]", "#[cfg(test)]");
    let mut rest = source.as_str();
    let mut kept = String::new();
    while let Some(at) = rest.find("#[cfg(test)]") {
        kept.push_str(&rest[..at]);
        let after = &rest[at + "#[cfg(test)]".len()..];
        let open = after.find('{');
        let semi = after.find(';');
        let skip = match (open, semi) {
            (Some(o), Some(s)) if s < o => s + 1,
            (Some(o), _) => {
                let mut depth = 0usize;
                let mut end = after.len();
                for (i, c) in after[o..].char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = o + i + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                end
            }
            (None, Some(s)) => s + 1,
            (None, None) => after.len(),
        };
        rest = &after[skip..];
    }
    kept.push_str(rest);
    kept.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}
