use super::word_count;

#[test]
fn words_are_whitespace_tokens_with_a_letter_or_digit() {
    assert_eq!(word_count("Fish & chips -- 2 ways."), 4);
    assert_eq!(word_count("  "), 0);
    assert_eq!(word_count("Sigur Rós, naïve café"), 4);
}
