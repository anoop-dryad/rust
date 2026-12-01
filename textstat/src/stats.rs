use std::collections::HashMap;

#[derive(Debug)]
pub struct TextStats {
    char_count: usize,
    word_count: usize,
    line_count: usize,
}

impl TextStats {
    /// Analyze the given text and compute its statistics.
    pub fn analyze(text: &str) -> Self {
        let char_count = text.chars().count();
        let word_count = text.split_whitespace().count();
        let line_count = text.lines().count();
        TextStats {
            char_count,
            word_count,
            line_count,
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

    pub fn word_frequencies(text: &str) -> HashMap<String, usize> {
        let mut map: HashMap<String, usize> = HashMap::new();
        for ele in text.split_whitespace() {
            *map.entry(ele.to_string()).or_insert(0) += 1;
        }

        map
    }

    pub fn top_n_words(text: &str, n: usize) -> Vec<(String, usize)> {
        let word_freq = TextStats::word_frequencies(text);
        let mut vector: Vec<(String, usize)> = word_freq.into_iter().collect();
        vector.sort_by(|a, b| b.1.cmp(&a.1));
        let top_n: Vec<(String, usize)> = vector.into_iter().take(n).collect();
        top_n
    }
}
