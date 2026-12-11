use std::collections::{HashMap, HashSet};
#[derive(Debug)]
pub struct TextStats {
    char_count: usize,
    word_count: usize,
    line_count: usize,
    word_frequency: HashMap<String, usize>,
}

impl TextStats {
    pub fn char_count(&self) -> usize {
        self.char_count
    }
    pub fn word_count(&self) -> usize {
        self.word_count
    }
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    /// Analyze the given text and compute its statistics.
    pub fn analyze(content: &str) -> Self {
        let char_count = content.chars().count();
        let word_count = content.split_whitespace().count();
        let line_count = content.lines().count();
        let word_frequency = Self::build_word_frequency(content);

        TextStats {
            char_count,
            word_count,
            line_count,
            word_frequency,
        }
    }

    fn build_word_frequency(content: &str) -> HashMap<String, usize> {
        let mut frequency_map: HashMap<String, usize> = HashMap::new();
        let stop_words = Self::stop_words();
        for word in content.split_whitespace() {
            let normalized_word = Self::normalize(word);
            if normalized_word.is_empty() || stop_words.contains(normalized_word.as_str()) {
                continue;
            }

            *frequency_map.entry(normalized_word).or_insert(0) += 1;
        }
        frequency_map
    }

    pub fn top_k_words(&self, k: usize) -> Vec<(String, usize)> {
        let mut freq_tuple: Vec<(String, usize)> = self
            .word_frequency
            .iter()
            .map(|(word, count)| (word.clone(), *count))
            .collect();

        freq_tuple.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        freq_tuple.into_iter().take(k).collect()
    }

    /// Build a human-readable summary line.
    pub fn summary(&self) -> String {
        format!(
            "Word Count : {}\nChar Count : {}\nLine Count : {}\n",
            self.word_count, self.char_count, self.line_count,
        )
    }

    fn normalize(word: &str) -> String {
        word.chars()
            .filter(|a| a.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    }

    fn stop_words() -> HashSet<&'static str> {
        ["a", "for", "of", "the", "is", "and", "or"]
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_word_frequency() {
        let word_freq = TextStats::build_word_frequency("This this is is is is my text to test");
        assert_eq!(word_freq.get("this"), Some(&2));
        assert_eq!(word_freq.get("text"), Some(&1));
    }

    #[test]
    fn test_normalize() {
        let candidates: Vec<(String, String)> = vec![
            ("&&&".to_string(), "".to_string()),
            ("Anoop".to_string(), "anoop".to_string()),
            ("2345".to_string(), "2345".to_string()),
            ("123$$%%87".to_string(), "12387".to_string()),
        ];

        for (input, result) in candidates {
            let normalized_word = TextStats::normalize(&input);
            assert_eq!(normalized_word, result);
        }
    }

    #[test]
    fn stop_words_filtered_regardless_of_case() {
        let map = TextStats::build_word_frequency("The the THE, cargo");
        assert_eq!(map.get("the"), None); // all case/punct variants filtered
        assert_eq!(map.get("cargo"), Some(&1));
    }
}
