//! Dictionary parsing, wordlist loading, static prefix/bigram suggestions,
//! and off-mutex background loading.
//!
//! Flattens grouped phonetic JSON dictionaries (`{"d":["দ",...], ...}`),
//! plain JSON word arrays (`["الله", ...]`), and newline-delimited `.txt`
//! wordlists (with optional `#` comments and trailing frequency counts) into
//! a single deduplicated list in file order. Zero personalization, zero
//! network access.

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Parsed offline English and Arabic dictionaries and static bigram tables.
#[derive(Debug, Default, Clone)]
pub struct LoadedDictionaries {
    pub english_words: Vec<String>,
    pub arabic_words: Vec<String>,
    pub english_bigrams: HashMap<String, Vec<String>>,
    pub arabic_bigrams: HashMap<String, Vec<String>>,
}

/// Thread-safe handle to offline dictionaries loaded in the background.
///
/// File I/O and parsing happen completely off-lock on a background thread;
/// once finished, the resulting [`Arc<LoadedDictionaries>`] is swapped in
/// under a brief write lock so IME startup stays instant.
#[derive(Clone)]
pub struct DictionaryStore {
    inner: Arc<RwLock<Arc<LoadedDictionaries>>>,
}

impl Default for DictionaryStore {
    fn default() -> Self {
        Self::empty()
    }
}

impl DictionaryStore {
    /// Create an empty store without spawning any background thread.
    pub fn empty() -> Self {
        Self {
            inner: Arc::new(RwLock::new(Arc::new(LoadedDictionaries::default()))),
        }
    }

    /// Create a store pre-populated with `loaded`.
    pub fn from_loaded(loaded: LoadedDictionaries) -> Self {
        Self {
            inner: Arc::new(RwLock::new(Arc::new(loaded))),
        }
    }

    /// Load EN/AR wordlists and bigrams synchronously from `dir`.
    /// Missing or unreadable files are silently skipped.
    pub fn load_from_dir_sync(dir: &Path) -> LoadedDictionaries {
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        LoadedDictionaries {
            english_words: read("english_dictionary.txt")
                .map(|s| parse_wordlist(&s))
                .unwrap_or_default(),
            arabic_words: read("arabic_dictionary.txt")
                .map(|s| parse_wordlist(&s))
                .unwrap_or_default(),
            english_bigrams: read("english_bigrams.txt")
                .map(|s| parse_bigrams(&s))
                .unwrap_or_default(),
            arabic_bigrams: read("arabic_bigrams.txt")
                .map(|s| parse_bigrams(&s))
                .unwrap_or_default(),
        }
    }

    /// Spawn a background thread to load EN/AR dictionaries and bigrams from
    /// `dir`, returning immediately with an empty snapshot until loading
    /// completes.
    pub fn spawn_load_from_dir(dir: PathBuf) -> Self {
        let store = Self::empty();
        let target = Arc::clone(&store.inner);
        let _ = std::thread::Builder::new()
            .name("shanti-dict-loader".to_string())
            .spawn(move || {
                let loaded = Arc::new(Self::load_from_dir_sync(&dir));
                if let Ok(mut guard) = target.write() {
                    *guard = loaded;
                }
            });
        store
    }

    /// Return the latest loaded snapshot without blocking on background I/O.
    pub fn snapshot(&self) -> Arc<LoadedDictionaries> {
        match self.inner.read() {
            Ok(guard) => Arc::clone(&guard),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    /// Replace the stored dictionaries immediately.
    pub fn replace(&self, loaded: LoadedDictionaries) {
        let next = Arc::new(loaded);
        match self.inner.write() {
            Ok(mut guard) => *guard = next,
            Err(mut poisoned) => **poisoned.get_mut() = next,
        }
    }
}

/// Parse a dictionary JSON payload (grouped object or flat array) into a
/// trimmed, deduplicated word list preserving first-seen file order.
///
/// Returns an empty list if `json` is malformed or not a JSON array/object.
pub fn parse_dictionary_json(json: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut seen = HashSet::new();
    let mut de = serde_json::Deserializer::from_str(json);
    let seed = DictionaryRootSeed {
        words: &mut words,
        seen: &mut seen,
    };
    if seed.deserialize(&mut de).is_err() {
        return Vec::new();
    }
    words
}

/// Parse either a `.txt` wordlist or a `.json` dictionary payload into a
/// trimmed, deduplicated word list preserving first-seen order.
///
/// - `.json` payloads starting with `[` or `{` are parsed via
///   [`parse_dictionary_json`] (supporting flat arrays and grouped objects).
/// - `.txt` payloads are parsed line by line: blank lines and `#` comment
///   lines are skipped, and optional trailing whitespace + frequency counts
///   (e.g. `"hello 12345"`) are stripped.
pub fn parse_wordlist(raw: &str) -> Vec<String> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let trimmed_start = raw.trim_start();
    if trimmed_start.starts_with('[') || trimmed_start.starts_with('{') {
        return parse_dictionary_json(trimmed_start);
    }

    let mut words = Vec::new();
    let mut seen = HashSet::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(word) = line.split_whitespace().next() {
            push_word(&mut words, &mut seen, word);
        }
    }
    words
}

/// Return static, read-only prefix suggestions from `words` capped at `limit`.
///
/// - Returns an empty list if `prefix.trim().is_empty()` or `limit == 0`.
/// - For ASCII/Latin prefixes, matches case-insensitively while preserving
///   typed casing (`"Hel"` -> `"Hello"`, `"HELP"` -> `"HELLO"`).
/// - For Arabic and other non-Latin scripts, performs exact prefix matching.
/// - Results are deduplicated and preserve dictionary order.
pub fn suggest_prefix(words: &[String], prefix: &str, limit: usize) -> Vec<String> {
    if prefix.trim().is_empty() || limit == 0 || words.is_empty() {
        return Vec::new();
    }

    let is_ascii = prefix.is_ascii();
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for word in words {
        let matched = if is_ascii {
            word.get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        } else {
            word.starts_with(prefix)
        };
        if !matched {
            continue;
        }

        let candidate = if is_ascii {
            adapt_ascii_case(word, prefix)
        } else {
            word.clone()
        };
        if seen.insert(candidate.clone()) {
            out.push(candidate);
            if out.len() >= limit {
                break;
            }
        }
    }

    out
}

fn adapt_ascii_case(word: &str, prefix: &str) -> String {
    let mut alpha_count = 0usize;
    let mut upper_count = 0usize;
    let mut first_is_upper = false;
    let mut rest_has_upper = false;

    for (idx, ch) in prefix.chars().enumerate() {
        if ch.is_ascii_alphabetic() {
            alpha_count += 1;
            if ch.is_ascii_uppercase() {
                upper_count += 1;
                if idx == 0 {
                    first_is_upper = true;
                } else {
                    rest_has_upper = true;
                }
            }
        }
    }

    if alpha_count >= 2 && upper_count == alpha_count {
        return word.to_ascii_uppercase();
    }
    if upper_count == 0 {
        return word.to_string();
    }
    if first_is_upper && !rest_has_upper {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            let mut out = String::with_capacity(word.len());
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
            return out;
        }
    }
    let mut out = String::with_capacity(word.len());
    out.push_str(prefix);
    out.push_str(&word[prefix.len()..]);
    out
}

fn normalize_bigram_key(prev: &str) -> String {
    let trimmed = prev.trim();
    if trimmed.is_ascii() {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

/// Parse static bigram next-word pairs from `.txt` or `.json` into a map
/// from normalized previous word to deduplicated next-word candidates in
/// frequency order.
///
/// - `.json` payloads must be an object mapping previous words to arrays of
///   next words (e.g. `{"prev": ["next1", "next2"]}`).
/// - `.txt` payloads accept `"prev\tnext"` or `"prev next"` lines (skipping
///   blank lines and `#` comments, stripping an optional UTF-8 BOM and
///   trailing columns such as frequency counts).
/// - ASCII previous-word keys are normalized to lowercase.
pub fn parse_bigrams(raw: &str) -> HashMap<String, Vec<String>> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let trimmed_start = raw.trim_start();
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut seen_by_key: HashMap<String, HashSet<String>> = HashMap::new();

    if trimmed_start.starts_with('{') {
        let Ok(serde_json::Value::Object(map)) =
            serde_json::from_str::<serde_json::Value>(trimmed_start)
        else {
            return out;
        };
        for (raw_prev, val) in map {
            let prev = normalize_bigram_key(&raw_prev);
            if prev.is_empty() {
                continue;
            }
            let Some(arr) = val.as_array() else {
                continue;
            };
            let list = out.entry(prev.clone()).or_default();
            let seen = seen_by_key.entry(prev).or_default();
            for item in arr {
                if let Some(s) = item.as_str() {
                    push_word(list, seen, s);
                }
            }
        }
        out.retain(|_, v| !v.is_empty());
        return out;
    }

    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(raw_prev) = parts.next() else {
            continue;
        };
        let Some(raw_next) = parts.next() else {
            continue;
        };
        if raw_next.starts_with('#') {
            continue;
        }
        let prev = normalize_bigram_key(raw_prev);
        if prev.is_empty() {
            continue;
        }
        let list = out.entry(prev.clone()).or_default();
        let seen = seen_by_key.entry(prev).or_default();
        push_word(list, seen, raw_next);
    }

    out.retain(|_, v| !v.is_empty());
    out
}

/// Static, context-aware next-word and prefix suggestion lookup.
///
/// - Returns empty if `limit == 0`.
/// - When `prefix.trim().is_empty()`, returns up to `limit` static next-word
///   followers from `bigrams` for `prev_word` (normalized lowercase for ASCII).
/// - When `prefix` is non-empty, places bigram followers of `prev_word` that
///   match `prefix` (with ASCII case preservation) first, then fills any
///   remaining slots up to `limit` from `suggest_prefix(words, prefix, limit)`,
///   deduplicated.
pub fn suggest_context(
    words: &[String],
    bigrams: &HashMap<String, Vec<String>>,
    prev_word: &str,
    prefix: &str,
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }

    let prev_key = normalize_bigram_key(prev_word);
    let followers = if prev_key.is_empty() {
        None
    } else {
        bigrams.get(&prev_key)
    };

    if prefix.trim().is_empty() {
        let Some(nexts) = followers else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for w in nexts {
            if seen.insert(w.clone()) {
                out.push(w.clone());
                if out.len() >= limit {
                    break;
                }
            }
        }
        return out;
    }

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Some(nexts) = followers {
        for cand in suggest_prefix(nexts, prefix, limit) {
            if seen.insert(cand.clone()) {
                out.push(cand);
                if out.len() >= limit {
                    return out;
                }
            }
        }
    }

    for cand in suggest_prefix(words, prefix, limit) {
        if seen.insert(cand.clone()) {
            out.push(cand);
            if out.len() >= limit {
                break;
            }
        }
    }

    out
}

fn push_word(words: &mut Vec<String>, seen: &mut HashSet<String>, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    if !seen.contains(trimmed) {
        let owned = trimmed.to_owned();
        seen.insert(owned.clone());
        words.push(owned);
    }
}

struct DictionaryRootSeed<'a> {
    words: &'a mut Vec<String>,
    seen: &'a mut HashSet<String>,
}

impl<'de> DeserializeSeed<'de> for DictionaryRootSeed<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for DictionaryRootSeed<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON array of words or a JSON object mapping keys to word arrays")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq
            .next_element_seed(WordSeed {
                words: self.words,
                seen: self.seen,
            })?
            .is_some()
        {}
        Ok(())
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        while map.next_key::<IgnoredAny>()?.is_some() {
            map.next_value_seed(OptionalWordArraySeed {
                words: self.words,
                seen: self.seen,
            })?;
        }
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }
}

struct OptionalWordArraySeed<'a> {
    words: &'a mut Vec<String>,
    seen: &'a mut HashSet<String>,
}

impl<'de> DeserializeSeed<'de> for OptionalWordArraySeed<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for OptionalWordArraySeed<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an optional JSON array of words")
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq
            .next_element_seed(WordSeed {
                words: self.words,
                seen: self.seen,
            })?
            .is_some()
        {}
        Ok(())
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }
}

struct WordSeed<'a> {
    words: &'a mut Vec<String>,
    seen: &'a mut HashSet<String>,
}

impl<'de> DeserializeSeed<'de> for WordSeed<'_> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for WordSeed<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a word string")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        push_word(self.words, self.seen, v);
        Ok(())
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
        push_word(self.words, self.seen, &v);
        Ok(())
    }

    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn flattens_grouped_object_in_file_order() {
        let json = r#"{"k":["ক","দু"],"d":["দ","দু"],"x":[]}"#;
        assert_eq!(parse_dictionary_json(json), vec!["ক", "দু", "দ"]);
    }

    #[test]
    fn accepts_plain_array() {
        let json = r#"["আমার","আমি"]"#;
        assert_eq!(parse_dictionary_json(json), vec!["আমার", "আমি"]);
    }

    #[test]
    fn drops_blanks_and_trims() {
        let json = r#"{"a":[" কথা ","   ",""]}"#;
        assert_eq!(parse_dictionary_json(json), vec!["কথা"]);
    }

    #[test]
    fn ignores_non_array_fields_and_invalid_json() {
        let json = r#"{"meta":{"v":1},"words":["hello",123,null,"world","hello"]}"#;
        assert_eq!(parse_dictionary_json(json), vec!["hello", "world"]);
        assert!(parse_dictionary_json("not json").is_empty());
        assert!(parse_dictionary_json("").is_empty());
    }

    #[test]
    fn parse_wordlist_supports_txt_with_comments_frequencies_and_dedup() {
        let raw = "\u{feff}# frequency wordlist\n\n  hello 12345  \nworld\t99\nhello 500\n# trailing\napple\n";
        assert_eq!(parse_wordlist(raw), vec!["hello", "world", "apple"]);
    }

    #[test]
    fn parse_wordlist_supports_json_array_and_grouped_object() {
        assert_eq!(
            parse_wordlist(r#"  ["alpha", "beta", "alpha"] "#),
            vec!["alpha", "beta"]
        );
        assert_eq!(
            parse_wordlist(r#"{"a":["apple","ant"],"b":["banana","apple"]}"#),
            vec!["apple", "ant", "banana"]
        );
    }

    #[test]
    fn suggest_prefix_english_case_preserving_and_dedup() {
        let words = vec![
            "hello".to_string(),
            "Hello".to_string(),
            "help".to_string(),
            "helper".to_string(),
            "world".to_string(),
        ];

        assert_eq!(
            suggest_prefix(&words, "hel", 5),
            vec!["hello", "Hello", "help", "helper"]
        );
        assert_eq!(
            suggest_prefix(&words, "Hel", 5),
            vec!["Hello", "Help", "Helper"]
        );
        assert_eq!(suggest_prefix(&words, "H", 2), vec!["Hello", "Help"]);
        assert_eq!(
            suggest_prefix(&words, "HEL", 5),
            vec!["HELLO", "HELP", "HELPER"]
        );
        assert_eq!(suggest_prefix(&words, "HELP", 5), vec!["HELP", "HELPER"]);
        assert_eq!(suggest_prefix(&words, "xyz", 5), Vec::<String>::new());
    }

    #[test]
    fn suggest_prefix_arabic_exact_and_empty_or_limit_guards() {
        let words = vec![
            "سلام".to_string(),
            "سماء".to_string(),
            "سلام".to_string(),
            "شكرا".to_string(),
        ];

        assert_eq!(suggest_prefix(&words, "س", 5), vec!["سلام", "سماء"]);
        assert_eq!(suggest_prefix(&words, "س", 1), vec!["سلام"]);
        assert!(suggest_prefix(&words, "", 5).is_empty());
        assert!(suggest_prefix(&words, "   ", 5).is_empty());
        assert!(suggest_prefix(&words, "س", 0).is_empty());
        assert!(suggest_prefix(&words, "ق", 5).is_empty());
    }

    #[test]
    fn parse_bigrams_supports_txt_and_json() {
        let txt = "\u{feff}# bigram table\n\nHow\tare\nHow are\nHow\tabout 42\ngood morning\ngood night\n";
        let map = parse_bigrams(txt);
        assert_eq!(
            map.get("how"),
            Some(&vec!["are".to_string(), "about".to_string()])
        );
        assert_eq!(
            map.get("good"),
            Some(&vec!["morning".to_string(), "night".to_string()])
        );

        let json = r#"{"How":["are","you","are"],"السلام":["عليكم","عليكم"]}"#;
        let jmap = parse_bigrams(json);
        assert_eq!(
            jmap.get("how"),
            Some(&vec!["are".to_string(), "you".to_string()])
        );
        assert_eq!(jmap.get("السلام"), Some(&vec!["عليكم".to_string()]));
    }

    #[test]
    fn suggest_context_ranks_bigrams_first_and_handles_empty_prefix() {
        let words = vec![
            "are".to_string(),
            "art".to_string(),
            "arm".to_string(),
            "about".to_string(),
            "علي".to_string(),
            "عليكم".to_string(),
        ];
        let bigrams = parse_bigrams("how\tare\nhow\tabout\nالسلام\tعليكم\n");

        assert_eq!(
            suggest_context(&words, &bigrams, "How", "", 5),
            vec!["are", "about"]
        );
        assert_eq!(
            suggest_context(&words, &bigrams, "HOW", "  ", 1),
            vec!["are"]
        );
        assert!(suggest_context(&words, &bigrams, "unknown", "", 5).is_empty());
        assert!(suggest_context(&words, &bigrams, "how", "a", 0).is_empty());

        assert_eq!(
            suggest_context(&words, &bigrams, "How", "a", 3),
            vec!["are", "about", "art"]
        );
        assert_eq!(
            suggest_context(&words, &bigrams, "how", "A", 3),
            vec!["Are", "About", "Art"]
        );

        assert_eq!(
            suggest_context(&words, &bigrams, "السلام", "", 5),
            vec!["عليكم"]
        );
        assert_eq!(
            suggest_context(&words, &bigrams, "السلام", "عل", 5),
            vec!["عليكم", "علي"]
        );
    }

    #[test]
    fn background_loader_loads_bundled_data_dir() {
        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let store = DictionaryStore::spawn_load_from_dir(data_dir);

        let deadline = Instant::now() + Duration::from_secs(10);
        let snap = loop {
            let s = store.snapshot();
            if !s.english_words.is_empty()
                && !s.arabic_words.is_empty()
                && !s.english_bigrams.is_empty()
                && !s.arabic_bigrams.is_empty()
            {
                break s;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for background dictionary loader"
            );
            std::thread::sleep(Duration::from_millis(10));
        };

        assert!(snap.english_words.len() > 10_000);
        assert!(snap.arabic_words.len() > 10_000);
        assert!(
            !suggest_context(&snap.english_words, &snap.english_bigrams, "thank", "", 3).is_empty()
        );
        assert!(
            !suggest_context(&snap.arabic_words, &snap.arabic_bigrams, "السلام", "", 3).is_empty()
        );
    }
}
