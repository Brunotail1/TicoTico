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

## Como instalar (Windows)

1. Abra a aba **Actions** do repositório, clique na execução mais recente de "Instalador Windows" e baixe o artefato **TicoTico-Windows**.
2. Dentro do zip há um `.msi` e um `-setup.exe`. Qualquer um instala o app.
3. Para importar um baralho: baixe o `.apkg` no site de baralhos compartilhados e dê dois cliques nele, arraste para a janela ou use "Importar baralho".

Para gerar uma versão pública com link fixo, crie uma tag `v0.1.0`: o GitHub publica o instalador em **Releases**.

## Desenvolvendo

```sh
cd app
npm install
npx tauri dev     # abre o app em modo de desenvolvimento
npx tauri build   # gera o instalador em target/release/bundle
```

Atalhos no estudo: **espaço** mostra a resposta, **1 a 4** respondem, **R** repete o áudio, **Esc** volta.
