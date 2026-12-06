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

1. Baixe o `TicoTico_1.0.0_x64-setup.exe` na página **Releases** do repositório (ou receba o arquivo de quem já tem).
2. Dê dois cliques. Se o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações** e depois em **Executar assim mesmo** (o app não tem assinatura digital paga, por isso o aviso).
3. Abra o TicoTico, crie o seu perfil e importe um baralho: baixe o `.apkg` no site de baralhos compartilhados e dê dois cliques nele, arraste para a janela ou use "Importar baralho". Se outra pessoa no mesmo PC já tem baralhos, use "Copiar baralhos de …".

Cada perfil tem os próprios baralhos, progresso e estatísticas. Os dados ficam em `%APPDATA%\app.ticotico.desktop`.

Para publicar uma versão nova, mude a versão em `Cargo.toml`, `app/package.json` e `app/src-tauri/tauri.conf.json` e crie uma tag `vX.Y.Z`: o GitHub gera o instalador e publica em **Releases**.

## Desenvolvendo

```sh
cd app
npm install
npx tauri dev     # abre o app em modo de desenvolvimento
npx tauri build   # gera o instalador em target/release/bundle
```

Atalhos no estudo: **espaço** mostra a resposta, **1 a 4** respondem, **R** repete o áudio, **Esc** volta.
