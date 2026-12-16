<p align="center">
  🇧🇷 Português | <a href="README.en.md">🇺🇸 English</a>
</p>

<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Ícone do RokuDeck">
</p>

<h1 align="center">RokuDeck</h1>

<p align="center">
  Controle e acompanhe as TVs e aparelhos Roku da sua rede, direto do PC com Windows.
</p>

<p align="center">
  <a href="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml"><img src="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Nukeer/rokudeck/releases/latest"><img src="https://img.shields.io/github/v/release/Nukeer/rokudeck?label=vers%C3%A3o" alt="Última versão"></a>
  <a href="https://github.com/Nukeer/rokudeck/releases"><img src="https://img.shields.io/github/downloads/Nukeer/rokudeck/total?label=downloads" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg" alt="Licença MIT"></a>
</p>

O RokuDeck encontra sozinho as Rokus da rede local, mostra o que cada uma está reproduzindo e vira um controle remoto completo no computador: teclado, apps, busca, links do YouTube, canais da TV aberta, macros, agendamentos e mais. Sem conta, sem nuvem.

![Aba “Agora”: o que está passando na TV da sala e o controle remoto](docs/img/now-dark.png)

## Recursos

**Controle e “Agora”**
- Descoberta automática das Rokus da rede, sem digitar IP; várias TVs ao mesmo tempo.
- Prévia do que está passando: app, estado, progresso e, na TV ao vivo, canal, programa e sinal.
- Controle remoto completo (com canal e entradas nas Roku TVs), atalhos de teclado, envio de texto e modo digitação.
- Apps instalados, busca global, links do YouTube, favoritos e canais da antena.
- Ligar pela rede (Wake-on-LAN) as TVs desligadas que o app já conhece.

**Automação**
- **Agendamentos**: ligar, desligar, abrir app, sintonizar canal ou executar macro em horários fixos.
- **Macros**: sequências de teclas, texto, apps e esperas, criadas passo a passo ou gravadas.
- **Atalhos globais**: controle a TV pelo teclado com o RokuDeck minimizado.
- **Timer de desligar**: depois de um tempo ou ao fim do vídeo.

**Família**
- **Controle parental**: limite diário de tempo por app e por TV.

**Dados**
- **Histórico de uso**: tempo por app e por TV, com gráfico, ranking e exportação em CSV.

**Integrações**
- **API local (HTTP)** com token e **MQTT / Home Assistant** com *discovery* ([docs/api.md](docs/api.md)).
- **Notificações do Windows**: TV ligou/desligou, programa novo, timer, limite, agendamento.

**Personalização**
- Apelidos, ordem e dispositivos ocultos; tema claro, escuro ou do sistema; português ou inglês.
- Fica na bandeja, inicia com o Windows e se atualiza sozinho.

**Tempo real (experimental)**
- Eventos da TV na hora pelo ECP-2, em vez de consultar a cada segundo ([docs/ecp2.md](docs/ecp2.md)).

Tudo isso está explicado, tela por tela, no **[guia de uso](docs/guia.md)**.

| Apps | Macros | Uso |
| --- | --- | --- |
| ![Aba Apps](docs/img/apps.png) | ![Aba Macros](docs/img/macros.png) | ![Aba Uso](docs/img/usage.png) |

## Download e instalação

1. Baixe o instalador `RokuDeck_x.y.z_x64-setup.exe` na página de [Releases](https://github.com/Nukeer/rokudeck/releases/latest).
2. Execute o instalador. Na primeira abertura, um assistente ajuda a deixar tudo pronto.

> **Aviso do SmartScreen.** O instalador ainda não tem assinatura digital (Authenticode), então o Windows pode mostrar “O Windows protegeu o computador”. Clique em **Mais informações › Executar assim mesmo**. A assinatura está sendo preparada: veja a [Code signing policy](#code-signing-policy) e [docs/assinatura.md](docs/assinatura.md). Se preferir, compile a partir do código (veja [Desenvolvimento](#desenvolvimento)).

Depois de instalado, o RokuDeck **se atualiza sozinho**: as versões novas chegam pelo próprio app, com a assinatura do pacote conferida antes de instalar.

## Requisitos e configuração da TV

- Windows 10 ou 11 (64 bits) com o WebView2, que já vem no Windows 11.
- O PC e a Roku na **mesma rede local** (mesmo roteador; evite a rede de convidados).
- Na Roku: **Configurações › Sistema › Configurações avançadas › Controle por apps móveis › Permissivo**. Em “Limitado”, a TV recusa as consultas de status e alguns comandos.
- No Windows: quando o Firewall perguntar, permita o RokuDeck em **Redes privadas**. Sem isso, a busca não encontra a TV.
- Para ligar a TV pela rede: **Configurações › Sistema › Energia › Inicialização rápida da TV** ativada na Roku.

Algo não funcionou? As **[perguntas frequentes](docs/faq.md)** cobrem TV não encontrada, acesso limitado, Wake-on-LAN, SmartScreen, antivírus, logs e mais.

## Privacidade

O RokuDeck não tem conta, anúncios nem telemetria. Configurações, dispositivos, histórico e logs ficam só neste PC (`%APPDATA%\com.rokudeck.app` e `%LOCALAPPDATA%\com.rokudeck.app`). As conexões de rede que ele faz são:

- **TVs Roku na rede local**: descoberta (SSDP e varredura da porta 8060), comandos e consultas pelo ECP (HTTP na porta 8060), Wake-on-LAN e, se ativado, o tempo real (ECP-2).
- **GitHub**: verificação de atualizações (`latest.json` do último release) e download do instalador ao atualizar. Dá para desligar em **Configurações › Atualizações**.
- **Opcionais, desligadas por padrão**: o broker MQTT que você configurar e a API local, que só escuta em `127.0.0.1` a não ser que você libere a rede local.

O backend valida tudo o que vem da interface, da API e do MQTT antes de falar com a TV. Os logs nunca registram o token da API nem as credenciais do MQTT, e o `.zip` de **Configurações › Diagnóstico › Exportar logs** sai com os endereços MAC e esses segredos mascarados. Detalhes de segurança da API em [docs/api.md](docs/api.md).

## Code signing policy

Política de assinatura de código do RokuDeck (em inglês, como pede a SignPath Foundation).

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

Signing is being set up: current releases are not signed yet.

- Committers and reviewers: [Nukeer](https://github.com/Nukeer)
- Approvers: [Nukeer](https://github.com/Nukeer)

Binaries are built from source by GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)) on GitHub-hosted runners, and every signing request is approved manually.

Privacy policy (see also [Privacidade](#privacidade)): This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The only automatic connection is the update check against GitHub releases, which can be turned off in **Settings › Updates** (**Configurações › Atualizações**). Everything else is the Roku TVs on the local network and the optional MQTT broker and local API that the user configures.

## Limitações

O RokuDeck usa o [External Control Protocol (ECP)](https://developer.roku.com/docs/developer-program/dev-tools/external-control-api.md) da Roku, e herda os limites dele: não há imagem da tela nem espelhamento; o título do filme ou episódio quase nunca é informado (só na TV ao vivo); alguns apps (ex.: Netflix) não informam a duração; o volume pode ser alterado, mas não lido.

## Desenvolvimento

**Stack:** [Tauri 2](https://v2.tauri.app/) (backend em Rust) + [Svelte 5](https://svelte.dev/) com TypeScript e Tailwind CSS v4.

**Pré-requisitos:** [Node.js](https://nodejs.org/) LTS (22.18+), [Rust](https://rustup.rs/) estável (1.92+), [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) e as [dependências do Tauri para Windows](https://v2.tauri.app/start/prerequisites/) (Build Tools do Visual Studio com C++).

```sh
npm install            # dependências do frontend e da CLI do Tauri
npm run tauri dev      # app em modo de desenvolvimento (recarrega ao salvar)
npm run dev            # só o frontend, em http://localhost:1420, com dados simulados
npm run tauri build    # instalador NSIS em src-tauri/target/release/bundle/nsis/
```

- **Modo simulado:** fora do Tauri (`npm run dev`), o app usa aparelhos falsos (“Sala”, “Quarto” e a TV desligada “Escritório”) e guarda as configurações no `localStorage`. As capturas da documentação saem desse modo, com `node scripts/docs-screenshots.mjs pt-BR` (e `en`) e o Edge em modo headless.
- **Build sem a chave do atualizador:** `npm run tauri build` também gera os artefatos assinados do atualizador e precisa da chave privada. Sem ela: `npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"`.
- **Antivírus:** alguns (ex.: Kaspersky) apagam os *build scripts* do Rust por falso positivo (`Acesso negado (os error 5)`); por isso o `src-tauri/Cargo.toml` compila os build scripts com `debug = true` em `[profile.release.build-override]`.
- **Notificações em desenvolvimento** aparecem como “Windows PowerShell”; no app instalado, como RokuDeck.

### Testes

```sh
npm run check                         # svelte-check + TypeScript
node --test "src/lib/*.test.mjs"      # testes do frontend (links, macros, teclas, dispositivos...)
cd src-tauri && cargo test            # backend Rust (ECP, SSDP, WOL, configurações, i18n...)
node scripts/check-links.mjs          # links e imagens relativos dos .md
```

Os testes de ponta a ponta (app real + servidor ECP falso, sem tocar em TVs de verdade) estão descritos em [e2e/README.md](e2e/README.md). Há também um teste manual de descoberta na rede real: `cargo test discover_live -- --ignored --nocapture`.

### Como funciona

```mermaid
flowchart LR
  UI["Frontend<br/>Svelte 5 + TypeScript"] -- "invoke() + eventos" --> CMD["Comandos Tauri<br/>(Rust)"]
  CMD --> ECP["Cliente ECP"] -- "HTTP :8060" --> ROKU[("Roku")]
  CMD --> DISC["Descoberta"] -- "SSDP + varredura :8060" --> ROKU
  CMD --> WOL["Wake-on-LAN"] -- "UDP broadcast :9 / :7" --> ROKU
  CMD --> FILES[("JSON na pasta de dados")]
  CMD --> INT["API local / MQTT"]
```

O frontend guarda o estado e consulta as TVs periodicamente; o backend em Rust valida as entradas, fala com a Roku pelo ECP e é a fonte da verdade das configurações (`settings.json`, com o evento `settings-changed`). Os textos estão em `src/lib/i18n/` (interface) e `src-tauri/src/i18n.rs` (erros e bandeja).

### Release

1. `npm run version:bump -- X.Y.Z` atualiza a versão em todos os arquivos e regenera o [CHANGELOG.md](CHANGELOG.md) com o [git-cliff](https://git-cliff.org) a partir dos commits ([Conventional Commits](https://www.conventionalcommits.org/pt-br/), com `(#N)` da issue).
2. Commit, tag `vX.Y.Z` e push: o workflow **Release** compila, assina os artefatos do atualizador e cria um release em **rascunho** com as notas da versão.
3. Revise e clique em **Publish release**: só então os apps instalados recebem a atualização (`releases/latest/download/latest.json`).

A chave privada do atualizador fica fora do repositório (no PC do mantenedor e no secret `TAURI_SIGNING_PRIVATE_KEY`); a pública está em `src-tauri/tauri.conf.json`. Sem ela, as versões instaladas não conseguem mais se atualizar: guarde uma cópia de segurança. A publicação no winget está em [docs/winget.md](docs/winget.md).

## Aviso legal

O RokuDeck é um projeto independente e não oficial. Não é afiliado, patrocinado nem endossado pela Roku, Inc. “Roku” é marca registrada da Roku, Inc.

## Licença

[MIT](LICENSE) © 2026 Nukeer
