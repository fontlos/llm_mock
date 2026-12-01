//! Utility functions

/// 按字符切分文本, `size` 将为至少为 1
pub fn split_text(text: &str, size: usize) -> Vec<String> {
    let size = size.max(1);
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(size)
        .map(|part| part.iter().collect())
        .collect()
}

/// 当前 Unix 时间戳
/// TODO: 暂时和 state 里的拆开
pub fn timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dur| dur.as_secs() as i64)
        .unwrap_or(0)
}
