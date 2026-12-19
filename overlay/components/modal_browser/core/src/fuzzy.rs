//! Fuzzy matching for the palette (tabs, commands, completions).
//!
//! The pattern's characters must appear in order in the text. Among all
//! alignments the best-scoring one is chosen with a small dynamic program,
//! in the spirit of fzf: matches at word starts and runs of consecutive
//! characters score higher, gaps cost a little. Smart case: an all-lowercase
//! pattern matches case-insensitively, any uppercase makes it exact.
//!
//! Inputs are bounded (pattern 64 chars, text 512 chars) so a hostile page
//! title cannot make ranking expensive.

/// Longest pattern considered, in characters.
pub const MAX_PATTERN_CHARS: usize = 64;
/// Longest text considered, in characters. The rest is ignored.
pub const MAX_TEXT_CHARS: usize = 512;

const SCORE_MATCH: i32 = 16;
const BONUS_START: i32 = 10;
const BONUS_BOUNDARY: i32 = 9;
const BONUS_CAMEL: i32 = 7;
const BONUS_CONSECUTIVE: i32 = 5;
const PENALTY_GAP_OPEN: i32 = 3;
const PENALTY_GAP_EXTEND: i32 = 1;
const NONE: i32 = i32::MIN / 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatch {
    pub score: i32,
    /// Character indices (not bytes) of matched characters in the text.
    pub positions: Vec<usize>,
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, '/' | '-' | '_' | '.' | ':' | '#' | '?' | '&' | '=' | '|')
}

fn bonus(prev: Option<char>, cur: char) -> i32 {
    match prev {
        None => BONUS_START,
        Some(p) if is_separator(p) => BONUS_BOUNDARY,
        Some(p) if p.is_lowercase() && cur.is_uppercase() => BONUS_CAMEL,
        Some(p) if !p.is_alphanumeric() && cur.is_alphanumeric() => BONUS_BOUNDARY,
        _ => 0,
    }
}

fn fold(c: char, case_sensitive: bool) -> char {
    if case_sensitive {
        c
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}

/// Fold each query term once, retaining the original smart-case decision.
#[derive(Debug)]
struct Term {
    chars: Vec<char>,
    case_sensitive: bool,
}

impl Term {
    fn new(pattern: &str) -> Self {
        let mut chars: Vec<char> = pattern.chars().take(MAX_PATTERN_CHARS).collect();
        let case_sensitive = chars.iter().any(|c| c.is_uppercase());
        for c in &mut chars {
            *c = fold(*c, case_sensitive);
        }
        Self {
            chars,
            case_sensitive,
        }
    }
}

/// Reused across candidates in a single search, released at its end.
#[derive(Default, Debug)]
struct Scratch {
    text: Vec<char>,
    bonuses: Vec<i32>,
    scores: Vec<i32>,
    runs: Vec<i32>,
    back: Vec<u16>,
}

/// Matches one pattern (no whitespace handling) against `text`.
pub fn fuzzy_match(pattern: &str, text: &str) -> Option<FuzzyMatch> {
    Scratch::default().find(&Term::new(pattern), text)
}

impl Scratch {
    fn find(&mut self, term: &Term, text: &str) -> Option<FuzzyMatch> {
        let p = &term.chars;
        if p.is_empty() {
            return Some(FuzzyMatch {
                score: 0,
                positions: Vec::new(),
            });
        }
        let t = &mut self.text;
        t.clear();
        t.extend(
            text.chars()
                .take(MAX_TEXT_CHARS)
                .map(|c| fold(c, term.case_sensitive)),
        );
        let (m, n) = (p.len(), t.len());
        if m > n {
            return None;
        }

        // Quick reject: the pattern must be a subsequence at all.
        {
            let mut it = t.iter();
            if !p.iter().all(|pc| it.any(|tc| tc == pc)) {
                return None;
            }
        }

        let bonuses = &mut self.bonuses;
        bonuses.clear();
        let mut previous = None;
        for c in text.chars().take(n) {
            bonuses.push(bonus(previous, c));
            previous = Some(c);
        }

        // Only the preceding row influences the next one. Store both rows
        // and keep just the winning predecessor per cell for backtracking.
        let score = &mut self.scores;
        let run_bonus = &mut self.runs;
        let back = &mut self.back;
        const {
            assert!(MAX_TEXT_CHARS <= u16::MAX as usize);
        }
        score.resize(2 * n, NONE);
        score[..n].fill(NONE);
        run_bonus.resize(2 * n, 0);
        // Only reachable cells are followed. Their run and predecessor are
        // always set at the same time as their score.
        back.resize(m * n, 0);
        for j in 0..n {
            if t[j] == p[0] {
                score[j] = SCORE_MATCH + bonuses[j];
                run_bonus[j] = bonuses[j];
            }
        }
        for i in 1..m {
            let prev = ((i - 1) % 2) * n;
            let row = (i % 2) * n;
            score[row..row + n].fill(NONE);
            // Best of row i-1 ending at least two columns back, with the gap
            // penalty already applied for the current column.
            let mut gap_best = NONE;
            let mut gap_from = usize::MAX;
            for j in 1..n {
                if j >= 2 {
                    let entering = score[prev + j - 2];
                    let extended = gap_best.saturating_sub(PENALTY_GAP_EXTEND);
                    if entering != NONE && entering - PENALTY_GAP_OPEN >= extended {
                        gap_best = entering - PENALTY_GAP_OPEN;
                        gap_from = j - 2;
                    } else {
                        gap_best = extended;
                    }
                }
                if t[j] != p[i] {
                    continue;
                }
                let adjacent = score[prev + j - 1];
                let mut best = NONE;
                let mut from = usize::MAX;
                let mut run = bonuses[j];
                if adjacent != NONE {
                    let inherited = run_bonus[prev + j - 1];
                    let char_bonus = bonuses[j].max(inherited).max(BONUS_CONSECUTIVE);
                    best = adjacent + char_bonus;
                    from = j - 1;
                    run = inherited.max(bonuses[j]);
                }
                if gap_best > NONE / 2 && gap_best + bonuses[j] > best {
                    best = gap_best + bonuses[j];
                    from = gap_from;
                    run = bonuses[j];
                }
                if from != usize::MAX {
                    score[row + j] = best + SCORE_MATCH;
                    back[i * n + j] = from as u16;
                    run_bonus[row + j] = run;
                }
            }
        }

        let last = ((m - 1) % 2) * n;
        let (end, &best) = score[last..last + n]
            .iter()
            .enumerate()
            .filter(|(_, s)| **s != NONE)
            .max_by_key(|(j, s)| (**s, std::cmp::Reverse(*j)))?;
        let mut positions = vec![0; m];
        let mut j = end;
        for i in (0..m).rev() {
            positions[i] = j;
            if i > 0 {
                j = usize::from(back[i * n + j]);
            }
        }
        Some(FuzzyMatch {
            score: best,
            positions,
        })
    }
}

/// Result of matching a whitespace-separated query against several fields
/// of one item (for a tab: title and URL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldsMatch {
    pub score: i32,
    /// Matched character indices per field.
    pub positions: Vec<Vec<usize>>,
}

/// Every term of `query` must match at least one field; each term counts
/// toward the field where it scores best. Earlier fields win ties, so a
/// title match beats a URL match of the same quality.
pub fn match_fields(query: &str, fields: &[&str]) -> Option<FieldsMatch> {
    Matcher::new(query).match_fields(fields)
}

#[derive(Debug)]
pub(crate) struct Matcher {
    terms: Vec<Term>,
    scratch: Scratch,
}

impl Matcher {
    pub(crate) fn new(query: &str) -> Self {
        Self {
            terms: query.split_whitespace().map(Term::new).collect(),
            scratch: Scratch::default(),
        }
    }

    pub(crate) fn match_fields(&mut self, fields: &[&str]) -> Option<FieldsMatch> {
        let mut positions = Vec::new();
        let mut score = 0;
        for term in &self.terms {
            let (field, m) = fields
                .iter()
                .enumerate()
                .filter_map(|(i, f)| self.scratch.find(term, f).map(|m| (i, m)))
                .max_by_key(|(i, m)| (m.score, std::cmp::Reverse(*i)))?;
            score += m.score;
            // Avoid allocating any result vectors when the first term misses.
            if positions.is_empty() {
                positions.resize_with(fields.len(), Vec::new);
            }
            if positions[field].is_empty() {
                positions[field] = m.positions;
            } else {
                positions[field].extend(m.positions);
            }
        }
        if self.terms.is_empty() {
            positions.resize_with(fields.len(), Vec::new);
        }
        for p in &mut positions {
            p.sort_unstable();
            p.dedup();
        }
        Some(FieldsMatch { score, positions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reusing_rows_preserves_matches_across_text_lengths_and_fields() {
        let long = format!("{}abc", "x".repeat(MAX_TEXT_CHARS - 3));
        for query in ["abc", "a bc", "a b a", "ABC", "é", "  "] {
            let mut matcher = Matcher::new(query);
            for fields in [
                [long.as_str(), "a-b-c"],
                ["", "cba"],
                ["AbC", "abcdef"],
                ["a", "bc"],
                ["éclair", "É"],
                ["a.b.c", long.as_str()],
            ] {
                assert_eq!(
                    matcher.match_fields(&fields),
                    match_fields(query, &fields),
                    "query {query}, fields {fields:?}",
                );
            }
        }
    }

    #[test]
    fn the_longest_alignment_can_end_at_the_last_allowed_character() {
        let pattern = "a".repeat(MAX_PATTERN_CHARS);
        let start = MAX_TEXT_CHARS - MAX_PATTERN_CHARS;
        let text = format!("{}{pattern}", ".".repeat(start));
        let result = fuzzy_match(&pattern, &text).unwrap();
        assert_eq!(
            result.positions,
            (start..MAX_TEXT_CHARS).collect::<Vec<_>>()
        );
    }
}
