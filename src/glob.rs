//! Glob matching for rule `paths:` patterns: `?`, `*`, `**`, and `{a,b}`
//! brace alternation.

use crate::pathutil::{strip_dot_slash, to_posix};

/// Match a POSIX-style path glob against a candidate path.
///
/// Supports `?` (any single character except `/`), `*` (any run within one path
/// segment), `**` (any run across segments, including `/`), and `{a,b}` brace
/// alternation, expanded to its alternatives before matching so the candidate
/// matches when any expansion does. Both inputs are normalized to forward
/// slashes with a leading `./` stripped.
pub(crate) fn glob_matches(pattern: &str, candidate: &str) -> bool {
    let candidate = to_posix(candidate);
    if candidate.len() > 4096 {
        return false;
    }
    expand_braces(&to_posix(pattern)).is_some_and(|variants| {
        variants.iter().any(|expanded| {
            matches_bytes(strip_dot_slash(expanded).as_bytes(), candidate.as_bytes())
        })
    })
}

/// Bound the entire expansion tree, including repeated identical alternatives.
pub(crate) fn expand_braces(pattern: &str) -> Option<Vec<String>> {
    if pattern.len() > 1024 {
        return None;
    }
    let mut pending = vec![pattern.to_owned()];
    let mut expanded = Vec::new();
    let mut remaining = 1024usize;
    while let Some(pattern) = pending.pop() {
        if let Some(open) = pattern.find('{')
            && let Some(close) = matching_brace(&pattern, open)
        {
            let alternatives = split_top_level_commas(&pattern[open + 1..close]);
            if alternatives.len() > 1 {
                remaining = remaining.checked_sub(alternatives.len())?;
                for alternative in alternatives {
                    pending.push(format!(
                        "{}{}{}",
                        &pattern[..open],
                        alternative.trim(),
                        &pattern[close + 1..]
                    ));
                }
                continue;
            }
        }
        expanded.push(pattern);
    }
    Some(expanded)
}

/// Byte offset of the `}` closing the `{` at `open`, accounting for nested
/// braces, or `None` when the brace is unbalanced.
fn matching_brace(pattern: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, character) in pattern[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }

    None
}

/// Split `text` on commas that sit outside any quotes or `{}`/`[]` nesting, so
/// a list separator is never confused with a comma inside a quoted value or a
/// `{a,b}` brace group.
pub(crate) fn split_top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0;

    for (offset, character) in text.char_indices() {
        if let Some(active) = quote {
            if character == active {
                quote = None;
            }
            continue;
        }

        match character {
            '\'' | '"' => quote = Some(character),
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&text[start..offset]);
                start = offset + 1;
            }
            _ => {}
        }
    }

    parts.push(&text[start..]);
    parts
}

/// Track reachable candidate offsets after each token, without recursion.
fn matches_bytes(mut pattern: &[u8], path: &[u8]) -> bool {
    let mut reachable = vec![false; path.len() + 1];
    reachable[0] = true;
    while let Some(&token) = pattern.first() {
        if let Some(rest) = pattern.strip_prefix(b"**/") {
            let mut seen = false;
            for (i, &byte) in path.iter().enumerate() {
                seen |= reachable[i];
                reachable[i + 1] |= seen && byte == b'/';
            }
            pattern = rest;
        } else if token == b'*' {
            let recursive = pattern.starts_with(b"**");
            for (i, &byte) in path.iter().enumerate() {
                reachable[i + 1] |= reachable[i] && (recursive || byte != b'/');
            }
            pattern = &pattern[if recursive { 2 } else { 1 }..];
        } else {
            for (i, &byte) in path.iter().enumerate().rev() {
                reachable[i + 1] = reachable[i]
                    && (if token == b'?' {
                        byte != b'/'
                    } else {
                        byte == token
                    });
            }
            reachable[0] = false;
            pattern = &pattern[1..];
        }
    }
    reachable[path.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_literal_matches_identical_path() {
        assert!(glob_matches("src/app.ts", "src/app.ts"));
    }

    #[test]
    fn glob_literal_rejects_a_different_path() {
        assert!(!glob_matches("src/app.ts", "src/app.js"));
    }

    #[test]
    fn glob_single_star_stays_within_one_segment() {
        assert!(glob_matches("src/*.css", "src/stage.css"));
    }

    #[test]
    fn glob_single_star_rejects_crossing_a_slash() {
        assert!(!glob_matches("src/*.css", "src/styles/stage.css"));
    }

    #[test]
    fn glob_double_star_crosses_segments() {
        assert!(glob_matches("src/**/*.css", "src/a/b/stage.css"));
    }

    #[test]
    fn glob_double_star_matches_zero_intermediate_segments() {
        assert!(glob_matches("src/**/*.css", "src/stage.css"));
    }

    #[test]
    fn glob_leading_double_star_matches_any_prefix() {
        assert!(glob_matches("**/tokens.css", "src/styles/tokens.css"));
    }

    #[test]
    fn glob_question_mark_matches_one_non_slash_character() {
        assert!(glob_matches("a?c.ts", "abc.ts"));
    }

    #[test]
    fn glob_question_mark_rejects_a_slash() {
        assert!(!glob_matches("a?c", "a/c"));
    }

    #[test]
    fn glob_brace_matches_a_listed_extension() {
        assert!(glob_matches("src/**/*.{css,astro,svelte}", "src/a/b.css"));
    }

    #[test]
    fn glob_brace_matches_a_middle_alternative() {
        assert!(glob_matches("src/**/*.{css,astro,svelte}", "src/a/b.astro"));
    }

    #[test]
    fn glob_brace_matches_a_trailing_alternative() {
        assert!(glob_matches(
            "src/**/*.{css,astro,svelte}",
            "src/a/b.svelte"
        ));
    }

    #[test]
    fn glob_brace_rejects_an_unlisted_extension() {
        assert!(!glob_matches("src/**/*.{css,astro}", "src/a/b.ts"));
    }

    #[test]
    fn glob_brace_expands_two_groups_independently() {
        assert!(glob_matches("{src,lib}/**/*.{ts,tsx}", "lib/a/b.tsx"));
    }
}
