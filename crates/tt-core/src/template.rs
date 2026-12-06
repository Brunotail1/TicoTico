//! Card template rendering compatible with Anki's template language:
//! {{Field}}, {{#Field}}…{{/Field}}, {{^Field}}…{{/Field}}, filters
//! (text, type, cloze, cloze-only, hint, tts, furigana, kana, kanji),
//! special fields (FrontSide, Tags, Type, Deck, Subdeck, Card, CardFlag)
//! and [sound:…] tags, which become playable audio references.

use std::collections::HashMap;

use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AvTag {
    Sound { file: String },
    Tts { lang: String, voices: Vec<String>, speed: f32, text: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct RenderedCard {
    pub question: String,
    pub answer: String,
    pub question_av: Vec<AvTag>,
    pub answer_av: Vec<AvTag>,
}

pub struct RenderContext<'a> {
    pub fields: HashMap<&'a str, &'a str>,
    pub card_ord: u32,
    pub is_cloze: bool,
    pub template_name: &'a str,
    pub notetype_name: &'a str,
    pub deck_name: &'a str,
    pub tags: &'a str,
    pub flag: u32,
}

#[derive(Debug, Clone)]
enum Node {
    Text(String),
    Replace { key: String, filters: Vec<String> },
    Section { key: String, inverted: bool, children: Vec<Node> },
}

static TAG_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\{\{(.*?)\}\}").unwrap());

fn parse(tmpl: &str) -> Vec<Node> {
    // stack of (key, inverted, children)
    let mut stack: Vec<(String, bool, Vec<Node>)> = vec![(String::new(), false, vec![])];
    let mut last = 0;
    for m in TAG_RE.captures_iter(tmpl) {
        let whole = m.get(0).unwrap();
        if whole.start() > last {
            stack.last_mut().unwrap().2.push(Node::Text(tmpl[last..whole.start()].to_string()));
        }
        last = whole.end();
        let inner = m[1].trim();
        if let Some(k) = inner.strip_prefix('#') {
            stack.push((k.trim().to_string(), false, vec![]));
        } else if let Some(k) = inner.strip_prefix('^') {
            stack.push((k.trim().to_string(), true, vec![]));
        } else if let Some(k) = inner.strip_prefix('/') {
            if stack.len() > 1 && stack.last().unwrap().0 == k.trim() {
                let (key, inverted, children) = stack.pop().unwrap();
                stack.last_mut().unwrap().2.push(Node::Section { key, inverted, children });
            }
        } else {
            let mut parts: Vec<String> = inner.split(':').map(|s| s.to_string()).collect();
            let key = parts.pop().unwrap_or_default().trim().to_string();
            // `tts en_US voices=x:Field` keeps its options in the filter text
            stack.last_mut().unwrap().2.push(Node::Replace { key, filters: parts });
        }
    }
    if last < tmpl.len() {
        stack.last_mut().unwrap().2.push(Node::Text(tmpl[last..].to_string()));
    }
    // unclosed sections: flatten
    while stack.len() > 1 {
        let (_, _, children) = stack.pop().unwrap();
        stack.last_mut().unwrap().2.extend(children);
    }
    stack.pop().unwrap().2
}

static HTML_TAG_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<[^>]*>").unwrap());
static SOUND_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\[sound:(.+?)\]").unwrap());
static CLOZE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?s)\{\{c(\d+)::(.*?)(?:::(.*?))?\}\}").unwrap());
static FURI_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r" ?([^ >]+?)\[(.+?)\]").unwrap());

pub fn strip_html(s: &str) -> String {
    let t = HTML_TAG_RE.replace_all(s, "");
    t.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

fn field_is_empty(s: &str) -> bool {
    strip_html(s).trim().is_empty() && !s.contains("<img")
}

pub fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Cloze numbers present in a field's text.
pub fn cloze_numbers(text: &str) -> Vec<u32> {
    let mut v: Vec<u32> = CLOZE_RE.captures_iter(text).filter_map(|c| c[1].parse().ok()).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn render_cloze(text: &str, ord: u32, question: bool, only: bool) -> String {
    let mut found = false;
    let out = CLOZE_RE.replace_all(text, |c: &Captures| {
        let n: u32 = c[1].parse().unwrap_or(0);
        let content = &c[2];
        if n == ord {
            found = true;
            if only {
                return content.to_string();
            }
            if question {
                let hint = c.get(3).map(|h| h.as_str()).unwrap_or("...");
                format!(
                    "<span class=\"cloze\" data-cloze=\"{}\" data-ordinal=\"{n}\">[{hint}]</span>",
                    escape_attr(content)
                )
            } else {
                format!("<span class=\"cloze\" data-ordinal=\"{n}\">{content}</span>")
            }
        } else if only {
            String::new()
        } else {
            format!("<span class=\"cloze-inactive\" data-ordinal=\"{n}\">{content}</span>")
        }
    });
    if !found && !only {
        // Anki shows nothing useful for a card whose cloze vanished
        return out.into_owned();
    }
    out.into_owned()
}

fn apply_filter(filter: &str, text: String, key: &str, ctx: &RenderContext, question: bool) -> String {
    let f = filter.trim();
    let (name, args) = f.split_once(' ').unwrap_or((f, ""));
    match name {
        "text" => strip_html(&text),
        "cloze" if ctx.is_cloze => render_cloze(&text, ctx.card_ord + 1, question, false),
        "cloze-only" if ctx.is_cloze => render_cloze(&text, ctx.card_ord + 1, question, true),
        "type" => {
            let expected = if ctx.is_cloze && text.contains("{{c") {
                strip_html(&render_cloze(&text, ctx.card_ord + 1, false, true))
            } else {
                strip_html(&text)
            };
            format!(
                "<div class=\"tt-typeans\" data-side=\"{}\" data-expected=\"{}\"></div>",
                if question { "q" } else { "a" },
                escape_attr(expected.trim())
            )
        }
        "hint" => {
            if field_is_empty(&text) {
                String::new()
            } else {
                format!(
                    "<details class=\"hint\"><summary>{}</summary><div>{}</div></details>",
                    escape_attr(key),
                    text
                )
            }
        }
        "tts" => {
            let mut lang = String::new();
            let mut voices = vec![];
            let mut speed = 1.0;
            for a in args.split_whitespace() {
                if let Some(v) = a.strip_prefix("voices=") {
                    voices = v.split(',').map(|s| s.to_string()).collect();
                } else if let Some(v) = a.strip_prefix("speed=") {
                    speed = v.parse().unwrap_or(1.0);
                } else if lang.is_empty() {
                    lang = a.to_string();
                }
            }
            let plain = if ctx.is_cloze && text.contains("{{c") {
                strip_html(&render_cloze(&text, ctx.card_ord + 1, question, false))
            } else {
                strip_html(&text)
            };
            format!(
                "[tts:{}|{}|{}|{}]",
                lang,
                voices.join(","),
                speed,
                plain.replace(']', ")").replace('[', "(")
            )
        }
        "furigana" => FURI_RE.replace_all(&text, "<ruby><rb>$1</rb><rt>$2</rt></ruby>").into_owned(),
        "kana" => FURI_RE.replace_all(&text, "$2").into_owned(),
        "kanji" => FURI_RE.replace_all(&text, "$1").into_owned(),
        _ => text,
    }
}

fn field_value(key: &str, ctx: &RenderContext, front_side: Option<&str>) -> Option<String> {
    match key {
        "FrontSide" => front_side.map(|s| s.to_string()),
        "Tags" => Some(ctx.tags.to_string()),
        "Type" => Some(ctx.notetype_name.to_string()),
        "Deck" => Some(ctx.deck_name.to_string()),
        "Subdeck" => Some(ctx.deck_name.rsplit("::").next().unwrap_or("").to_string()),
        "Card" => Some(ctx.template_name.to_string()),
        "CardFlag" => Some(if ctx.flag > 0 { format!("flag{}", ctx.flag) } else { String::new() }),
        k => ctx.fields.get(k).map(|s| s.to_string()),
    }
}

fn render_nodes(nodes: &[Node], ctx: &RenderContext, question: bool, front: Option<&str>, out: &mut String) {
    for n in nodes {
        match n {
            Node::Text(t) => out.push_str(t),
            Node::Replace { key, filters } => {
                let Some(mut v) = field_value(key, ctx, front) else {
                    if !key.is_empty() {
                        out.push_str(&format!("<span class=\"tt-missing\">{{{{{}}}}}</span>", escape_attr(key)));
                    }
                    continue;
                };
                for f in filters.iter().rev() {
                    v = apply_filter(f, v, key, ctx, question);
                }
                out.push_str(&v);
            }
            Node::Section { key, inverted, children } => {
                let empty = field_value(key, ctx, front).map(|v| field_is_empty(&v)).unwrap_or(true);
                if empty == *inverted {
                    render_nodes(children, ctx, question, front, out);
                }
            }
        }
    }
}

static TTS_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\[tts:([^|\]]*)\|([^|\]]*)\|([^|\]]*)\|([^\]]*)\]").unwrap());

/// Replaces [sound:…] and tts markers with replay buttons and collects the tags.
fn extract_av(html: &str, side: &str, offset: usize, tags: &mut Vec<AvTag>) -> String {
    let with_sound = SOUND_RE.replace_all(html, |c: &Captures| {
        let idx = offset + tags.len();
        tags.push(AvTag::Sound { file: c[1].trim().to_string() });
        format!("<button class=\"replay-button\" data-av=\"{side}:{idx}\" aria-label=\"Tocar áudio\"></button>")
    });
    TTS_RE
        .replace_all(&with_sound, |c: &Captures| {
            let idx = offset + tags.len();
            tags.push(AvTag::Tts {
                lang: c[1].to_string(),
                voices: c[2].split(',').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(),
                speed: c[3].parse().unwrap_or(1.0),
                text: c[4].to_string(),
            });
            format!("<button class=\"replay-button\" data-av=\"{side}:{idx}\" aria-label=\"Ouvir\"></button>")
        })
        .into_owned()
}

pub fn render_card(qfmt: &str, afmt: &str, ctx: &RenderContext) -> RenderedCard {
    let mut q_raw = String::new();
    render_nodes(&parse(qfmt), ctx, true, None, &mut q_raw);
    let mut question_av = vec![];
    let question = extract_av(&q_raw, "q", 0, &mut question_av);

    // FrontSide on the answer keeps the question's buttons but they refer to "q" tags.
    let mut a_raw = String::new();
    render_nodes(&parse(afmt), ctx, false, Some(&question), &mut a_raw);
    let mut answer_av = vec![];
    let answer = extract_av(&a_raw, "a", 0, &mut answer_av);
    RenderedCard { question, answer, question_av, answer_av }
}

/// True if this template would produce a non-empty question for these fields.
pub fn question_nonempty(qfmt: &str, ctx: &RenderContext) -> bool {
    let mut with = String::new();
    render_nodes(&parse(qfmt), ctx, true, None, &mut with);
    let empty_fields: HashMap<&str, &str> = ctx.fields.keys().map(|k| (*k, "")).collect();
    let empty_ctx = RenderContext { fields: empty_fields, ..*ctx };
    let mut without = String::new();
    render_nodes(&parse(qfmt), &empty_ctx, true, None, &mut without);
    strip_html(&with).trim() != strip_html(&without).trim() || (with.contains("<img") && !without.contains("<img"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(fields: &'a [(&'a str, &'a str)], cloze: bool, ord: u32) -> RenderContext<'a> {
        RenderContext {
            fields: fields.iter().copied().collect(),
            card_ord: ord,
            is_cloze: cloze,
            template_name: "Card 1",
            notetype_name: "Basic",
            deck_name: "English::Book 1",
            tags: "",
            flag: 0,
        }
    }

    #[test]
    fn basic_and_sections_and_sound() {
        let f = [("Front", "dog"), ("Back", "cão [sound:dog.mp3]"), ("Extra", "")];
        let c = ctx(&f, false, 0);
        let r = render_card(
            "{{Front}}{{#Extra}}X{{/Extra}}{{^Extra}}Y{{/Extra}}",
            "{{FrontSide}}<hr id=answer>{{Back}} {{Subdeck}}",
            &c,
        );
        assert_eq!(r.question, "dogY");
        assert!(r.answer.starts_with("dogY<hr id=answer>cão <button class=\"replay-button\" data-av=\"a:0\""));
        assert!(r.answer.ends_with("Book 1"));
        assert_eq!(r.answer_av, vec![AvTag::Sound { file: "dog.mp3".into() }]);
    }

    #[test]
    fn cloze() {
        let f = [("Text", "{{c1::Paris}} is in {{c2::France::country}}")];
        let c = ctx(&f, true, 1);
        let r = render_card("{{cloze:Text}}", "{{cloze:Text}}", &c);
        assert!(r.question.contains("[country]"));
        assert!(r.question.contains("cloze-inactive\" data-ordinal=\"1\">Paris"));
        assert!(r.answer.contains("<span class=\"cloze\" data-ordinal=\"2\">France</span>"));
        assert_eq!(cloze_numbers(f[0].1), vec![1, 2]);
    }

    #[test]
    fn type_and_tts_and_nonempty() {
        let f = [("Word", "<b>house</b>"), ("Rev", "")];
        let c = ctx(&f, false, 0);
        let r = render_card("{{tts en_US:Word}}{{type:Word}}", "{{type:Word}}", &c);
        assert!(r.question.contains("data-expected=\"house\""));
        assert!(matches!(&r.question_av[0], AvTag::Tts { lang, text, .. } if lang == "en_US" && text == "house"));
        assert!(question_nonempty("{{Word}}", &c));
        assert!(!question_nonempty("{{#Rev}}{{Rev}}{{/Rev}}", &c));
    }
}
