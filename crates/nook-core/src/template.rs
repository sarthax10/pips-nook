//! The template language used by widgets and theme icons. Deliberately tiny, so a shared widget
//! can never do more than fill in text.
//!
//! ```text
//! {{time.hm}}                         a value
//! {{#if option.show_date}} … {{/if}}  shown when the value is set (not empty, "false" or "0")
//! {{#if a}} … {{else}} … {{/if}}
//! {{#unless weather.ok}} … {{/unless}}
//! ```
//!
//! Unknown names render as nothing, so a typo can't break a widget's SVG.

use crate::Values;

pub fn render(template: &str, values: &Values) -> String {
    let mut out = String::with_capacity(template.len() + 64);
    render_into(template, values, &mut out);
    out
}

fn truthy(values: &Values, key: &str) -> bool {
    values.get(key).is_some_and(|v| !v.is_empty() && v != "false" && v != "0")
}

fn render_into(mut rest: &str, values: &Values, out: &mut String) {
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return;
        };
        let tag = after[..end].trim();
        let body_start = &after[end + 2..];

        if let Some(key) = tag.strip_prefix("#if ").or_else(|| tag.strip_prefix("#unless ")) {
            let block = if tag.starts_with("#if") { "if" } else { "unless" };
            let (body, tail) = split_block(body_start, block);
            let (yes, no) = split_else(body);
            let show = truthy(values, key.trim()) == (block == "if");
            render_into(if show { yes } else { no }, values, out);
            rest = tail;
        } else {
            if let Some(v) = values.get(tag) {
                out.push_str(v);
            }
            rest = body_start;
        }
    }
    out.push_str(rest);
}

/// Split `text` at the `{{/block}}` that closes the block we are in, allowing nesting.
fn split_block<'a>(text: &'a str, block: &str) -> (&'a str, &'a str) {
    let (open_if, open_unless) = ("{{#if ", "{{#unless ");
    let close = format!("{{{{/{block}}}}}");
    let mut depth = 0usize;
    let mut i = 0;
    while i < text.len() {
        let t = &text[i..];
        if t.starts_with(open_if) || t.starts_with(open_unless) {
            depth += 1;
        } else if t.starts_with("{{/if}}") || t.starts_with("{{/unless}}") {
            if depth == 0 && t.starts_with(&close) {
                return (&text[..i], &text[i + close.len()..]);
            }
            depth = depth.saturating_sub(1);
        }
        i += t.chars().next().map_or(1, char::len_utf8);
    }
    (text, "")
}

/// Split a block body at its own top-level `{{else}}`.
fn split_else(body: &str) -> (&str, &str) {
    let mut depth = 0usize;
    let mut i = 0;
    while i < body.len() {
        let t = &body[i..];
        if t.starts_with("{{#if ") || t.starts_with("{{#unless ") {
            depth += 1;
        } else if t.starts_with("{{/if}}") || t.starts_with("{{/unless}}") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && t.starts_with("{{else}}") {
            return (&body[..i], &body[i + 8..]);
        }
        i += t.chars().next().map_or(1, char::len_utf8);
    }
    (body, "")
}

/// Escape text for use inside SVG.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(pairs: &[(&str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn fills_values_and_drops_unknown() {
        let v = values(&[("time.hm", "9:41")]);
        assert_eq!(render("<t>{{ time.hm }}{{nope}}</t>", &v), "<t>9:41</t>");
    }

    #[test]
    fn if_else_and_unless() {
        let v = values(&[("on", "true"), ("off", "false")]);
        assert_eq!(render("{{#if on}}A{{else}}B{{/if}}", &v), "A");
        assert_eq!(render("{{#if off}}A{{else}}B{{/if}}", &v), "B");
        assert_eq!(render("{{#unless off}}C{{/unless}}", &v), "C");
    }

    #[test]
    fn nested_blocks() {
        let v = values(&[("a", "1"), ("b", "")]);
        assert_eq!(render("{{#if a}}x{{#if b}}y{{else}}z{{/if}}w{{/if}}", &v), "xzw");
    }

    #[test]
    fn unclosed_tag_is_kept_as_text() {
        assert_eq!(render("a {{b", &Values::new()), "a {{b");
    }
}
