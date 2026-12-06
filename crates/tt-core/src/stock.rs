//! Note types that come with a fresh TicoTico collection.

use crate::model::{Notetype, NotetypeKind, Template};

const CSS: &str = ".card {\n  font-family: Nunito, system-ui, sans-serif;\n  font-size: 24px;\n  line-height: 1.5;\n  text-align: center;\n  color: #1C1917;\n  background-color: #FFFFFF;\n}\n.cloze {\n  font-weight: 800;\n  color: #C2410C;\n}\n";

fn t(name: &str, q: &str, a: &str) -> Template {
    Template { name: name.into(), qfmt: q.into(), afmt: a.into() }
}

fn nt(id: i64, name: &str, kind: NotetypeKind, fields: &[&str], templates: Vec<Template>) -> Notetype {
    Notetype {
        id,
        name: name.into(),
        kind,
        css: CSS.into(),
        sort_field: 0,
        fields: fields.iter().map(|s| s.to_string()).collect(),
        templates,
        latex_pre: String::new(),
        latex_post: String::new(),
    }
}

pub fn stock_notetypes() -> Vec<Notetype> {
    let back = "{{FrontSide}}\n\n<hr id=answer>\n\n{{Verso}}";
    vec![
        nt(1001, "Básico", NotetypeKind::Normal, &["Frente", "Verso"], vec![t("Cartão 1", "{{Frente}}", back)]),
        nt(
            1002,
            "Básico (e cartão invertido)",
            NotetypeKind::Normal,
            &["Frente", "Verso"],
            vec![
                t("Cartão 1", "{{Frente}}", back),
                t("Cartão 2", "{{Verso}}", "{{FrontSide}}\n\n<hr id=answer>\n\n{{Frente}}"),
            ],
        ),
        nt(
            1003,
            "Básico (digite a resposta)",
            NotetypeKind::Normal,
            &["Frente", "Verso"],
            vec![t("Cartão 1", "{{Frente}}\n\n{{type:Verso}}", "{{Frente}}\n\n<hr id=answer>\n\n{{type:Verso}}")],
        ),
        nt(
            1004,
            "Omissão de palavras",
            NotetypeKind::Cloze,
            &["Texto", "Verso Extra"],
            vec![t("Omissão", "{{cloze:Texto}}", "{{cloze:Texto}}<br>\n{{Verso Extra}}")],
        ),
        nt(
            1005,
            "Inglês (palavra, áudio e tradução)",
            NotetypeKind::Normal,
            &["Palavra", "Pronúncia", "Áudio", "Tradução", "Exemplo", "Imagem"],
            vec![t(
                "Cartão 1",
                "<div class=word>{{Palavra}}</div>\n{{#Pronúncia}}<div class=ipa>{{Pronúncia}}</div>{{/Pronúncia}}\n{{#Áudio}}{{Áudio}}{{/Áudio}}{{^Áudio}}{{tts en_US:Palavra}}{{/Áudio}}",
                "{{FrontSide}}\n<hr id=answer>\n{{#Imagem}}<div>{{Imagem}}</div>{{/Imagem}}\n<div class=tr>{{Tradução}}</div>\n{{#Exemplo}}<div class=ex>{{Exemplo}}</div>{{/Exemplo}}",
            )],
        ),
    ]
}
