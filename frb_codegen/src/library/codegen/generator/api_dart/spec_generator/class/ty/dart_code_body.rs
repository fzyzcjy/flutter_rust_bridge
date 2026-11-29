//! Detects `dart_code` declarations that would shadow the Rust object's own members.
//!
//! When `dart_code` is mixed into the generated class, a member named like one of
//! `RustOpaque`'s own members would silently replace it. Only declarations at brace
//! depth zero are inspected; comments, strings, and member bodies are ignored.

const RESERVED_MEMBERS: &[&str] = &[
    "dispose",
    "isDisposed",
    "move",
    "frbInternalCstEncode",
    "frbInternalSseEncode",
];

/// Returns the first reserved name declared at the top level of `body`, if any.
pub(crate) fn reserved_member(body: &str) -> Option<&'static str> {
    headers(body).iter().find_map(|header| {
        declared_names(header).iter().find_map(|name| {
            RESERVED_MEMBERS
                .iter()
                .copied()
                .find(|reserved| reserved == name)
        })
    })
}

pub(crate) fn reserved_member_names() -> &'static str {
    "dispose, isDisposed, move, frbInternalCstEncode, frbInternalSseEncode"
}

/// The names a declaration header can declare: for each comma-separated declarator,
/// the last identifier before its parameter list or initializer.
///
/// Directives and `static` members cannot shadow the mixed-in instance members.
fn declared_names(header: &str) -> Vec<String> {
    let text = strip_annotations(header);
    let first_word = text.split_whitespace().next().unwrap_or_default();
    if ["static", "import", "export", "part", "library"].contains(&first_word) {
        return vec![];
    }
    let head = text.split(['(', '=']).next().unwrap_or_default();
    head.split(',').filter_map(last_ident).collect()
}

fn strip_annotations(text: &str) -> &str {
    let mut rest = text.trim_start();
    while let Some(after_at) = rest.strip_prefix('@') {
        let name_len = after_at
            .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.'))
            .unwrap_or(after_at.len());
        rest = after_at[name_len..].trim_start();
        if let Some(after_paren) = rest.strip_prefix('(') {
            rest = after_matching_paren(after_paren)
                .unwrap_or_default()
                .trim_start();
        }
    }
    rest
}

fn after_matching_paren(text: &str) -> Option<&str> {
    let mut depth = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(&text[index + 1..]),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn last_ident(text: &str) -> Option<String> {
    text.rsplit(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .find(|token| !token.is_empty())
        .map(str::to_owned)
}

/// Splits the body into declaration headers, which are the text of each member up to
/// its body (`{`) or terminator (`;`) at brace depth zero.
fn headers(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut headers = Vec::new();
    let mut buffer = String::new();
    let mut depth = 0i32;
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '/' && chars.get(index + 1) == Some(&'/') {
            index += 2;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'*') {
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            index = (index + 2).min(chars.len());
            continue;
        }
        if ch == '\'' || ch == '"' {
            index = skip_string(&chars, index);
            if depth == 0 {
                buffer.push(' ');
            }
            continue;
        }
        if ch == '{' {
            if depth == 0 {
                headers.push(std::mem::take(&mut buffer));
            }
            depth += 1;
            index += 1;
            continue;
        }
        if ch == '}' {
            depth = (depth - 1).max(0);
            index += 1;
            continue;
        }
        if ch == ';' && depth == 0 {
            headers.push(std::mem::take(&mut buffer));
            index += 1;
            continue;
        }
        if depth == 0 {
            buffer.push(ch);
        }
        index += 1;
    }
    if !buffer.trim().is_empty() {
        headers.push(buffer);
    }
    headers
}

fn skip_string(chars: &[char], start: usize) -> usize {
    let quote = chars[start];
    let triple = chars.get(start + 1) == Some(&quote) && chars.get(start + 2) == Some(&quote);
    if triple {
        let mut index = start + 3;
        while index + 2 < chars.len()
            && !(chars[index] == quote && chars[index + 1] == quote && chars[index + 2] == quote)
        {
            index += 1;
        }
        return (index + 3).min(chars.len());
    }
    let mut index = start + 1;
    while index < chars.len() && chars[index] != quote {
        if chars[index] == '\\' {
            index += 2;
            continue;
        }
        index += 1;
    }
    (index + 1).min(chars.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_names_are_detected_in_each_declaration_form() {
        assert_eq!(reserved_member("void dispose() {}"), Some("dispose"));
        assert_eq!(
            reserved_member("bool get isDisposed => true;"),
            Some("isDisposed")
        );
        assert_eq!(reserved_member("set move(bool? value) {}"), Some("move"));
        assert_eq!(
            reserved_member("int frbInternalCstEncode({bool? move}) => 0;"),
            Some("frbInternalCstEncode")
        );
        assert_eq!(reserved_member("final bool move = false;"), Some("move"));
    }

    #[test]
    fn comments_strings_static_members_and_directives_are_ignored() {
        assert_eq!(reserved_member(""), None);
        assert_eq!(
            reserved_member("// void dispose() {}\n/* set move(x) {} */"),
            None
        );
        assert_eq!(reserved_member("int extra() => 1;"), None);
        assert_eq!(reserved_member("static void dispose() {}"), None);
        assert_eq!(reserved_member("final text = 'void dispose() {}';"), None);
        assert_eq!(reserved_member("int triple() => '''dispose''';"), None);
        assert_eq!(reserved_member("import 'show dispose.dart';"), None);
    }

    #[test]
    fn annotations_and_generic_types_reveal_the_declared_name() {
        assert_eq!(
            reserved_member("@override\n  bool get isDisposed => true;"),
            Some("isDisposed")
        );
        assert_eq!(
            reserved_member("@Deprecated('x')\nvoid dispose() {}"),
            Some("dispose")
        );
        assert_eq!(
            reserved_member("Map<String, int> get move => {};"),
            Some("move")
        );
    }

    #[test]
    fn nested_bodies_are_not_mistaken_for_declarations() {
        assert_eq!(
            reserved_member("factory Base() {\n  set move(x) {}\n  return Base.empty();\n}"),
            None
        );
    }

    #[test]
    fn annotation_parentheses_are_matched_by_depth() {
        assert_eq!(
            reserved_member("@JsonKey(readValue: f(x))\nvoid dispose() {}"),
            Some("dispose")
        );
        assert_eq!(reserved_member("@Anno(f(x)\nvoid dispose() {}"), None);
    }

    #[test]
    fn unterminated_and_escaped_headers_are_still_scanned() {
        assert_eq!(reserved_member("void dispose()"), Some("dispose"));
        assert_eq!(reserved_member("final text = 'dispose\\'s';"), None);
    }
}
