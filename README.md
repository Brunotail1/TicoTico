# TicoTico

App de flashcards para Windows, feito para estudar inglês com os baralhos
compartilhados do AnkiWeb. Baixe um baralho (.apkg) ou exporte sua coleção
(.colpkg), abra no TicoTico e tudo vem junto: texto, imagens, áudios,
pronúncia, tradução e o seu progresso.

> TicoTico é um projeto independente. Ele lê o formato de arquivo .apkg, mas
> não é afiliado ao Anki nem ao AnkiWeb.

## Estrutura

| Pasta | O que tem |
| --- | --- |
| `crates/tt-core` | Núcleo em Rust: leitura de .apkg/.colpkg (formato antigo e novo), banco próprio, agendamento FSRS, renderização das cartas |
| `app/` | App desktop (Tauri 2 + React) com o visual "Ninho" |

## Rodando os testes do núcleo

```sh
cargo test
# com pacotes reais (opcional): pasta com user_legacy.colpkg, modern_book1.apkg …
TT_FIXTURES=/caminho/para/pacotes cargo test
```
