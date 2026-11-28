//! 流式分片工具

/// 按字符切分文本, 每块最多 `chunk_size` 个字符, `chunk_size` 为 0 时按 1 处理.
pub fn split_text(text: &str, chunk_size: usize) -> Vec<String> {
    let size = chunk_size.max(1);
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(size)
        .map(|part| part.iter().collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::split_text;

    #[test]
    fn empty_text_has_no_chunk() {
        assert!(split_text("", 4).is_empty());
    }

    #[test]
    fn keeps_text_shorter_than_chunk() {
        assert_eq!(split_text("你好", 8), vec!["你好".to_string()]);
    }

    #[test]
    fn splits_on_exact_boundary() {
        assert_eq!(
            split_text("abcdefgh", 4),
            vec!["abcd".to_string(), "efgh".to_string()]
        );
    }

    #[test]
    fn keeps_remainder_as_last_chunk() {
        assert_eq!(
            split_text("abcdefg", 3),
            vec!["abc".to_string(), "def".to_string(), "g".to_string()]
        );
    }

    #[test]
    fn splits_multibyte_text_by_char() {
        assert_eq!(
            split_text("你好世界🙂!", 2),
            vec!["你好".to_string(), "世界".to_string(), "🙂!".to_string()]
        );
    }

    #[test]
    fn zero_chunk_size_falls_back_to_one() {
        assert_eq!(split_text("ab", 0), vec!["a".to_string(), "b".to_string()]);
    }
}
