# joaomjensen.com

Meu site pessoal: um Cloudflare Worker escrito em **Rust** (compilado para WebAssembly), com uma página simples e redirecionadores que contam cliques nas minhas redes.

Ao vivo em [joaomjensen.com](https://joaomjensen.com).

## O que ele faz

- `GET /` serve a página inicial (HTML estático embutido no binário).
- `GET /r/{nome}` redireciona para uma das minhas redes (`github`, `linkedin`, `instagram`) e registra o clique. Nome desconhecido retorna `404`.

Os destinos ficam numa lista fixa no código, nunca vêm do visitante, então não há risco de *open redirect*.

## Stack

- [Rust](https://www.rust-lang.org/) + [`workers-rs`](https://github.com/cloudflare/workers-rs) (compila para Wasm)
- [axum](https://github.com/tokio-rs/axum) para as rotas
- [Cloudflare Workers](https://workers.cloudflare.com/) + [D1](https://developers.cloudflare.com/d1/) (SQLite) para guardar os cliques

## Privacidade

Eu conto cliques, mas não guardo o seu IP. Cada clique grava:

- o nome do link (`github`, `linkedin`...);
- o **país** (cabeçalho `CF-IPCountry` da Cloudflare);
- um identificador anônimo do visitante: um hash SHA-256 de `salt + IP + user-agent`. O salt é um segredo do servidor, então o hash não pode ser revertido para o IP;
- a data e a hora.

Se o segredo não estiver configurado, o visitante é gravado como `unknown` em vez de um hash fraco.

## Como rodar

Pré-requisitos: [Rust](https://rustup.rs/) com o alvo `wasm32-unknown-unknown`, Node.js e `pkg-config` + `libssl-dev` (no Ubuntu).

```bash
rustup target add wasm32-unknown-unknown

# segredo local (o arquivo está no .gitignore)
echo 'HASH_SALT=troque-por-um-texto-longo-e-aleatorio' > .dev.vars

# cria a tabela no banco local
npx wrangler d1 migrations apply site-db --local

# sobe em http://localhost:8787
npx wrangler dev
```

Para conferir os cliques gravados:

```bash
npx wrangler d1 execute site-db --local --command "SELECT * FROM clicks"
```

## Testes

```bash
cargo test
```

Cobrem a lista de destinos e a função que gera o identificador do visitante (mesma entrada gera o mesmo hash, entradas diferentes geram hashes diferentes, e o IP não aparece no resultado).

## Deploy

```bash
npx wrangler secret put HASH_SALT
npx wrangler d1 migrations apply site-db --remote
npx wrangler deploy
```

## Estrutura

```
src/lib.rs                       Worker: rotas, hash do visitante, gravação no D1
public/index.html                página inicial
migrations/0001_create_clicks.sql  tabela de cliques
wrangler.toml                    configuração do Worker e do binding do D1
```

## Licença

[MIT](LICENSE)