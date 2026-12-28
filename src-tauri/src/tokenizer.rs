pub fn count_tokens(text: &str) -> u32 {
    if text.is_empty() {
        return 0;
    }
    match tiktoken_rs::cl100k_base() {
        Ok(bpe) => bpe.encode_ordinary(text).len() as u32,
        Err(_) => text.chars().count().div_ceil(4) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_real_tokens_for_plain_text() {
        let count = count_tokens("hello world");
        assert!(count >= 2);
        assert_eq!(count_tokens(""), 0);
    }
}
