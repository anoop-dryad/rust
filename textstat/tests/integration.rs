use textstat::TextStats;

#[test]
fn analyze_count_correctly() {
    let text = "This is a sample string";
    let stats = TextStats::analyze(text);
    assert_eq!(stats.char_count(), 23);
    assert_eq!(stats.word_count(), 5);
    assert_eq!(stats.line_count(), 1);
}
#[test]
fn empty_string() {
    let stats = TextStats::analyze("");
    assert_eq!(stats.word_count(), 0);
    assert_eq!(stats.char_count(), 0);
    assert_eq!(stats.line_count(), 0);
}

#[test]
fn multiple_lines() {
    let stats = TextStats::analyze("line one\nline two\nline three");
    assert_eq!(stats.line_count(), 3);
    assert_eq!(stats.word_count(), 6);
}

#[test]
fn first_word_works() {
    assert_eq!(TextStats::first_word("hello world"), Some("hello"));
    assert_eq!(TextStats::first_word(""), None); // the no-null case!
}
