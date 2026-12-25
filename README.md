# joaomjensen.com

Meu site pessoal: um Cloudflare Worker escrito em **Rust** (compilado para WebAssembly), com uma página simples e redirecionadores para as minhas redes, com contagem de visitas.

Ao vivo em [joaomjensen.com](https://joaomjensen.com).

## O que ele faz

- `GET /` serve a página inicial (HTML estático embutido no binário) e registra a visita.
- `GET /r/{nome}` redireciona para uma das minhas redes (`github`, `linkedin`, `instagram`) e registra a visita. Nome desconhecido retorna `404`.

Os destinos ficam numa lista fixa no código, nunca vêm do visitante, então não há risco de *open redirect*.

## Stack

- [Rust](https://www.rust-lang.org/) + [`workers-rs`](https://github.com/cloudflare/workers-rs) (compila para Wasm)
- [axum](https://github.com/tokio-rs/axum) para as rotas
- [Cloudflare Workers](https://workers.cloudflare.com/) + [D1](https://developers.cloudflare.com/d1/) (SQLite) para guardar as visitas

## Privacidade

Eu conto as visitas à página inicial e os cliques nos links, mas não guardo o seu IP. Cada visita grava:

- o domínio acessado (`joaomjensen.com`);
- o caminho acessado (`/`, `/r/github`, `/r/linkedin`...);
- o **país** (cabeçalho `CF-IPCountry` da Cloudflare), quando disponível;
- um identificador **pseudônimo** do visitante: um hash SHA-256 de `salt + IP + user-agent`. O mesmo IP e navegador geram sempre o mesmo identificador, o que permite reconhecer visitas repetidas. O salt é um segredo do servidor e, sem ele, não é viável descobrir o IP a partir do hash;
- a data e a hora.

Se o segredo não estiver configurado, o visitante é gravado como `unknown` em vez de um hash fraco, e um erro aparece nos logs.

Bots que se identificam no user-agent (buscadores, previews de link, scripts) não são gravados.

## Como rodar

Pré-requisitos: [Rust](https://rustup.rs/) com o alvo `wasm32-unknown-unknown`, Node.js e `pkg-config` + `libssl-dev` (no Ubuntu).

```bash
rustup target add wasm32-unknown-unknown

# segredo local (o arquivo está no .gitignore)
echo 'HASH_SALT=troque-por-um-texto-longo-e-aleatorio' > .dev.vars

# aplica as migrations no banco local
npx wrangler d1 migrations apply site-db --local

# sobe em http://localhost:8787
npx wrangler dev
```

Para conferir as visitas gravadas (acesse pelo navegador: `curl` é tratado como bot):

```bash
npx wrangler d1 execute site-db --local --command "SELECT * FROM visits"
```

## Testes

```bash
cargo test
```

Cobrem a lista de destinos, a regra de quando gravar uma visita (método, status e filtro de bots) e a função que gera o identificador do visitante (mesma entrada gera o mesmo hash, entradas diferentes geram hashes diferentes, e o IP não aparece no resultado).

## Deploy

```bash
npx wrangler secret put HASH_SALT
npx wrangler d1 migrations apply site-db --remote
npx wrangler deploy
```

## Estrutura

```
src/lib.rs                                   Worker: rotas, filtro de bots, hash do visitante, gravação no D1
public/index.html                            página inicial
migrations/0001_create_clicks.sql            tabela original de cliques
migrations/0002_rename_clicks_to_visits.sql  renomeia para visits e adiciona host e path
wrangler.toml                                configuração do Worker e do binding do D1
```

## Licença

[MIT](LICENSE)