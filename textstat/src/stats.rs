use std::collections::HashMap;

#[derive(Debug)]
pub struct TextStats {
    char_count: usize,
    word_count: usize,
    line_count: usize,
    word_frequency: HashMap<String, usize>,
}

impl TextStats {
    /// Analyze the given text and compute its statistics.
    pub fn analyze(text: &str) -> Self {
        let char_count = text.chars().count();
        let word_count = text.split_whitespace().count();
        let line_count = text.lines().count();
        let word_frequency = Self::build_frequencies(text);
        TextStats {
            char_count,
            word_count,
            line_count,
            word_frequency,
        }
    }

    /// Return the first word of the text, if there is one.
    pub fn first_word(text: &str) -> Option<&str> {
        text.split_whitespace().next()
    }

    /// Build a human-readable summary line.
    pub fn summary(&self) -> String {
        format!(
            "Word Count : {}\nChar Count : {}\nLine Count : {}\n",
            self.word_count, self.char_count, self.line_count,
        )
    }

    pub fn char_count(&self) -> usize {
        self.char_count
    }
    pub fn word_count(&self) -> usize {
        self.word_count
    }
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    fn build_frequencies(text: &str) -> HashMap<String, usize> {
        let mut map: HashMap<String, usize> = HashMap::new();
        for ele in text.split_whitespace() {
            *map.entry(ele.to_string()).or_insert(0) += 1;
        }

        map
    }

    pub fn top_n_words(&self, n: usize) -> Vec<(String, usize)> {
        let mut vector: Vec<(String, usize)> = self
            .word_frequency
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        vector.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); // second comp for the tie break to sort alphabatically.
        let top_n: Vec<(String, usize)> = vector.into_iter().take(n).collect();
        top_n
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn test_word_frequency() {
        let word_freq = TextStats::build_frequencies("This is my text to test");
        assert_eq!(word_freq.get("This"), Some(&1));
        assert_eq!(word_freq.get("text"), Some(&1));
    }
}
