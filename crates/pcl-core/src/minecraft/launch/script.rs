//! Launch script quoting and access-token masking helpers.

/// Batch tokens break on whitespace and shell metacharacters; quote those arguments.
pub(crate) fn quote_windows(arg: &str) -> String {
    // CE 语义：参数已经自带结尾引号时不再二次包裹，否则含空格、盘符或 cmd 元字符才补引号。
    let needs_quotes = arg.contains(' ')
        || arg.contains(":\\")
        || arg
            .chars()
            .any(|c| matches!(c, '\t' | ';' | '&' | '|' | '<' | '>' | '^' | '(' | ')'));
    if needs_quotes && !arg.ends_with('"') {
        format!("\"{arg}\"")
    } else {
        arg.to_owned()
    }
}

/// 对齐 CE 的 `McLogFilter.FilterAccessToken`：保留前后各 5 个字符，中间用 `F` 打码。
/// UUID 与 token 相同（离线登录等场景）时不打码。
pub(crate) fn filter_access_token(script: String, token: Option<&str>, uuid: &str) -> String {
    let Some(token) = token.filter(|token| token.len() >= 10 && *token != uuid) else {
        return script;
    };
    let chars: Vec<char> = token.chars().collect();
    let masked: String = chars[..5]
        .iter()
        .copied()
        .chain(std::iter::repeat_n('F', chars.len() - 10))
        .chain(chars[chars.len() - 5..].iter().copied())
        .collect();
    script.replace(token, &masked)
}

pub(crate) fn quote_unix(arg: &str) -> String {
    format!("'{}'", arg.replace('\'', "'\\''"))
}
