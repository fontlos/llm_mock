//! 简单 glob 匹配, 只支持 '*' (任意长度) 与 '?' (单字符), 避免引入正则依赖.

/// 大小写不敏感的 glob 匹配.
pub fn glob_match(pattern: &str, value: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let value: Vec<char> = value.to_lowercase().chars().collect();

    // 经典双指针回溯: 记录最近一个 '*' 的位置, 避免递归爆炸.
    let (mut pi, mut vi) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;

    while vi < value.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == value[vi]) {
            pi += 1;
            vi += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            pi += 1;
            mark = vi;
        } else if let Some(star_pos) = star {
            pi = star_pos + 1;
            mark += 1;
            vi = mark;
        } else {
            return false;
        }
    }

    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn matches_wildcards() {
        assert!(glob_match("*", "gpt-4o"));
        assert!(glob_match("gpt-4*", "GPT-4o-mini"));
        assert!(glob_match("claude-?-5", "claude-3-5"));
        assert!(!glob_match("gpt-4*", "claude-3"));
        assert!(glob_match("", ""));
        assert!(!glob_match("", "x"));
    }
}
