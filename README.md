<p align="center">
  🇧🇷 Português | <a href="README.en.md">🇺🇸 English</a>
</p>

<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Ícone do RokuDeck">
</p>

<h1 align="center">RokuDeck</h1>

<p align="center">
  Monitore e controle TVs e aparelhos Roku da sua rede local, direto do PC.
</p>

<p align="center">
  <a href="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml"><img src="https://github.com/Nukeer/rokudeck/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg" alt="Licença MIT"></a>
</p>

RokuDeck é um app de desktop para Windows que encontra sozinho os dispositivos Roku da rede, mostra o que cada um está reproduzindo e oferece um controle remoto completo com teclado, busca, links do YouTube e canais da TV aberta.

![Aba "Agora": prévia do que está tocando e controle remoto](docs/screenshots/agora.png)

| Buscar & Links | Canais (Roku TV) | TV desligada (Wake-on-LAN) |
| --- | --- | --- |
| ![Aba Buscar & Links](docs/screenshots/buscar-links.png) | ![Aba Canais](docs/screenshots/canais.png) | ![TV desligada](docs/screenshots/offline.png) |

## Funcionalidades

- **Descoberta automática**: SSDP (`roku:ecp`) em todas as interfaces de rede, em paralelo com uma varredura da porta 8060 na sub-rede /24 local. Não é preciso digitar IP.
- **Várias TVs ao mesmo tempo**: a lista lateral mostra cada dispositivo com o app aberto e o progresso; o selecionado é atualizado a cada segundo e os demais a cada 5 s.
- **Prévia do que está passando**: app em uso, estado (reproduzindo, pausado, carregando), barra de progresso, tempo decorrido e restante. Na TV ao vivo, mostra canal, nome do programa, descrição, classificação e qualidade do sinal.
- **Controle remoto completo**: direcionais, OK, voltar, início, replay, opções (*), mídia, volume, ligar/desligar (com opções separadas de ligar e desligar), busca e "achar controle". Em Roku TVs também há canal +/- e seleção de entrada (Antena, HDMI 1 a 4, AV).
- **Segurar para repetir**: setas, retroceder/avançar e volume repetem enquanto o botão ou a tecla estiver pressionado.
- **Atalhos de teclado** (valem quando o foco não está num campo de texto, numa janela/painel aberto nem num controle focado pelo teclado em que a tecla tem função própria, como `Enter`/`Espaço` num botão ou as setas nas abas; a regra está em `src/lib/keys.ts`):

  | Tecla | Ação |
  | --- | --- |
  | `←` `↑` `→` `↓` | Direcionais |
  | `Enter` | OK |
  | `Backspace` / `Esc` | Voltar |
  | `H` | Início |
  | `Espaço` | Reproduzir/pausar |
  | `,` / `.` | Retroceder / avançar |
  | `+` (ou `=`) / `-` | Volume |
  | `M` | Mudo |
  | `R` | Replay instantâneo |
  | `I` | Opções (*) |

- **Tema claro, escuro ou do sistema**: em **Configurações › Aparência**; "Sistema" acompanha o Windows na hora, inclusive a barra de título.
- **Acessibilidade**: navegação completa pelo teclado (`Tab`, setas nas abas e nos controles segmentados, `Esc` fecha painéis e devolve o foco a quem os abriu), foco sempre visível, nomes acessíveis nos botões só com ícone, avisos lidos por leitores de tela, contraste WCAG AA nos dois temas e animações reduzidas quando o Windows pede menos movimento.
- **Envio de texto**: um campo para mandar texto para a busca da TV e um **modo digitação**, que encaminha cada tecla digitada para a TV (`Esc` sai do modo).
- **Apps**: grade com os apps instalados e seus ícones; um clique abre o app.
- **Busca global**: abre a busca da Roku já preenchida, em todos os apps ou num app específico (com opção de abrir o conteúdo direto).
- **Links do YouTube e favoritos**: cole um link (`youtube.com/watch`, `youtu.be`, Shorts, lives, embed etc.) para abrir o vídeo na TV. Links e conteúdos de qualquer app (por `contentId` e tipo de mídia) podem ser salvos como favoritos.
- **Canais da TV (Roku TV)**: lista de canais da antena com filtro, canais ocultos opcionais e indicação do canal no ar; um clique sintoniza.
- **Wake-on-LAN**: TVs já vistas antes aparecem em "Desligadas / fora da rede" com um botão **Ligar**, que envia o *magic packet* e tenta `PowerOn`.
- **Agendamentos**: em **Configurações › Agendamentos**, ligue (Wake-on-LAN + `PowerOn`), desligue, volte ao início, abra um app, sintonize um canal (Roku TV) ou **execute uma macro** em horários fixos, escolhendo os dias da semana (atalhos "Todos os dias", "Dias úteis", "Fim de semana") e uma TV ou "Todas as TVs". Cada agendamento tem **Testar agora**; a seção mostra as próximas execuções e o histórico, e uma falha aparece como aviso. Só roda com o RokuDeck aberto (pode ficar na bandeja; ative "Iniciar com o Windows"): horários perdidos com o PC desligado ou em espera não são executados depois (há só ~2 min de tolerância ao voltar da suspensão). Para ligar a TV e abrir um app, crie dois agendamentos com um minuto de diferença ou agende uma macro com a sequência inteira (se a macro for excluída, a seção avisa e a execução falha com uma mensagem clara).
- **Bandeja do sistema**: fechar a janela só a esconde na bandeja; a dica do ícone mostra o que está tocando (ex.: `Sala — Netflix ▶ 42:10 / faltam 1:17:50`). "Sair" no menu da bandeja encerra o app.
- **Lembra a última TV** usada e a seleciona na próxima abertura.
- **Apelidos, ordem e dispositivos ocultos**: passe o mouse sobre um dispositivo na barra lateral para **Renomear** (lápis; também no título do painel; `Enter` salva, `Esc` cancela, "Restaurar nome original" volta ao nome da TV), arrastar pela alça para reordenar (ou `Alt+↑/↓` com o dispositivo em foco) e **Ocultar** (ex.: a TV do vizinho numa rede compartilhada; "Mostrar ocultas (N)" no fim da lista). O apelido aparece em todo o app, nas notificações e na dica da bandeja. Ocultar só afeta a lista e os seletores: agendamentos, notificações e controle parental continuam valendo. Em **Configurações › Dispositivos** dá para editar tudo isso e **Esquecer** um dispositivo (se ainda estiver na rede, ele volta na próxima busca).
- **Assistente de primeira execução**: na primeira abertura, um guia rápido ajuda a escolher o idioma, liberar o RokuDeck no Firewall do Windows (redes privadas), deixar a TV em **Controle por apps móveis › Permissivo** e encontrar as TVs na rede. Dá para revê-lo em **Configurações › Assistente de configuração**.
- **Português ou inglês**: em **Configurações** (ícone de engrenagem na barra lateral), escolha o idioma da interface, das mensagens e do menu da bandeja. No modo **Automático** (padrão), o app segue o idioma do Windows: português para qualquer variante de português e inglês para os demais. A troca vale na hora, sem reiniciar.
- **Macros de teclas** (desligadas por padrão; ative em **Configurações › Macros de teclas**): sequências de passos — teclas, texto, abrir app, sintonizar canal, esperar e buscar — executadas com um clique na TV selecionada, com intervalo configurável entre os passos, progresso e botão de cancelar. Na aba **Macros**, crie uma macro passo a passo ou clique em **Gravar** e use o controle, os apps, os canais e o texto do RokuDeck normalmente: cada comando vai para a TV e vira um passo (as pausas longas viram passos "Esperar"); ao parar, o editor abre para dar nome e ajustar. Uma macro por TV de cada vez; o RokuDeck precisa ficar aberto até o fim. Também dá para **agendar** uma macro (ação "Executar macro" nos agendamentos) e ligá-la a um **atalho global** (em **Configurações › Atalhos globais**, lista "Macros"; roda na TV selecionada; excluir a macro remove o atalho).
- **Notificações do Windows** (desligadas por padrão): em **Configurações › Notificações do Windows**, avisos quando uma TV liga ou desliga (conferido a cada 30 s; "desligou" só após duas leituras seguidas, para ignorar quedas do Wi-Fi, e nada é avisado na abertura do app), quando começa outro programa no canal sintonizado da TV ao vivo (a cada minuto), do timer de desligar (aviso e disparo) quando o controle parental atinge um limite, quando um **agendamento** falha (só as execuções automáticas; opção "Também quando der certo") e quando termina uma **macro iniciada por atalho global** (desligado por padrão). Cada tipo tem o seu interruptor, e há um botão **Enviar notificação de teste**. Clicar na notificação traz o RokuDeck para a frente (enquanto o aviso está na tela; não a partir da Central de Ações). Só funciona com o app aberto (pode ficar na bandeja).
- **Histórico de uso** (desligado por padrão; ative em **Configurações › Histórico de uso**): registra quanto tempo cada app fica aberto em cada TV (a tela inicial e o protetor de tela não contam; TV com a tela apagada também não) e quanto desse tempo estava reproduzindo. A aba **Uso** mostra, para os últimos 7 ou 30 dias ou um mês, o tempo total, a média por dia, o app mais usado, um gráfico de barras empilhadas por dia (com dica ao passar o mouse ou focar e a opção **Ver como tabela**) e o ranking dos apps, filtrando por TV. Dá para escolher por quantos dias guardar (30 a 365), **Exportar CSV** (salvo em Downloads) e **Apagar histórico**. Os dados ficam só neste PC (`usage_history.json`) e nunca são enviados para a internet; o tempo só é registrado com o RokuDeck aberto (pode ficar na bandeja).
- **Tempo real (ECP-2, experimental)** (desligado por padrão): em **Configurações › Tempo real (ECP-2)**, o RokuDeck abre uma conexão WebSocket com cada dispositivo e recebe da TV, na hora, as mudanças de app, de reprodução e de energia, em vez de só perguntar a cada segundo. Enquanto conectado, o dispositivo selecionado é consultado só a cada ~5 s como garantia; sem conexão, volta sozinho ao modo normal. Um selo "tempo real" na lista mostra o estado de cada dispositivo. Só leitura: nenhum comando passa por essa conexão. O ECP-2 é o protocolo (não documentado pela Roku) do app móvel oficial e pode mudar numa atualização da TV; detalhes e fontes em [docs/ecp2.md](docs/ecp2.md).
- **Integração com automação residencial** (desligada por padrão): em **Configurações › API local (HTTP)**, uma API HTTP/JSON em `127.0.0.1:8765` protegida por token (listar TVs, ler o estado, enviar teclas, abrir apps, ligar/desligar e executar macros); em **Configurações › MQTT / Home Assistant**, o estado de cada TV é publicado num broker MQTT, comandos são recebidos por tópicos e, com o *discovery*, as TVs aparecem no Home Assistant (app atual, ligada, interruptor e botões do controle). Rotas, tópicos e exemplos com `curl` em [docs/api.md](docs/api.md).
- **Atualização automática**: ao abrir, o app verifica (em segundo plano) se há versão nova no GitHub e mostra um aviso discreto com **Atualizar** / **Depois**. Em **Configurações › Atualizações** dá para desligar a verificação ao abrir, ver a versão atual, **Verificar agora** e **Baixar e instalar** com barra de progresso. A assinatura do pacote é conferida antes de instalar e o app reinicia sozinho.

## Limitações

O RokuDeck usa o [External Control Protocol (ECP)](https://developer.roku.com/docs/developer-program/dev-tools/external-control-api.md) da Roku, que tem limites:

- **Sem imagem da tela**: não há captura de tela nem espelhamento de vídeo. A "prévia" é só informação (app, estado, tempo).
- **Título do conteúdo**: o ECP normalmente não informa o nome do filme ou episódio. O título só aparece na TV ao vivo (nome do programa) ou quando o app, raramente, o expõe.
- **Duração**: alguns apps (ex.: Netflix) não informam a duração, então não há tempo restante nem barra de progresso completa.
- **Volume**: dá para aumentar, diminuir e silenciar, mas não para ler o nível atual.
- **Controle por apps móveis**: em firmwares mais novos a Roku bloqueia consultas e comandos por padrão. Se o app avisar que a TV recusou o comando, abra na Roku **Configurações › Sistema › Configurações avançadas › Controle por apps móveis** e escolha **Permissivo**.
- **Wake-on-LAN**:
  - a TV precisa ter sido vista ligada pelo app ao menos uma vez (para guardar o endereço MAC);
  - a opção **Inicialização rápida da TV** (ou modo de espera em rede) deve estar ativada em **Configurações › Sistema › Energia**;
  - o PC e a TV precisam estar no mesmo segmento de rede;
  - por Wi-Fi pode não funcionar em alguns modelos.

## Instalação

1. Baixe o instalador (`RokuDeck_x.y.z_x64-setup.exe`) na página de [Releases](https://github.com/Nukeer/rokudeck/releases).
2. Execute o instalador.

O executável não é assinado digitalmente, então o Windows SmartScreen pode mostrar "O Windows protegeu o computador". Clique em **Mais informações › Executar assim mesmo**. Se preferir, compile você mesmo a partir do código (veja abaixo).

Na primeira execução, o Windows pode pedir permissão de rede para o app: ela é necessária para a descoberta (SSDP/UDP) e o Wake-on-LAN.

Depois de instalado, o RokuDeck **se atualiza sozinho**: as versões novas chegam pelo próprio app (aviso ao abrir ou **Configurações › Atualizações**), sem precisar baixar o instalador de novo. O app consulta o `latest.json` do último release **publicado** nesta página.

### Logs e diagnóstico

O app grava um log em `%LOCALAPPDATA%\com.rokudeck.app\logs\rokudeck.log` (até ~2 MB por arquivo, mantendo os 5 mais recentes), incluindo erros da interface e panics. Para relatar um problema, abra **Configurações › Diagnóstico** e clique em **Exportar logs**: é gerado um `RokuDeck-logs-AAAAMMDD-HHMM.zip` na pasta Downloads (logs, configurações e dispositivos conhecidos, com os endereços MAC mascarados) para anexar à issue. Ative **Logs detalhados** só enquanto reproduz o problema. **Abrir pasta de logs** mostra a pasta no Explorer.

## Desenvolvimento

### Pré-requisitos

- [Node.js](https://nodejs.org/) LTS (22.18 ou mais novo para rodar o teste de links sem transpilar)
- [Rust](https://rustup.rs/) estável (1.92 ou mais novo)
- [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), que já vem no Windows 11
- As [dependências do Tauri para Windows](https://v2.tauri.app/start/prerequisites/) (Build Tools do Visual Studio com C++)

### Comandos

```sh
npm install            # dependências do frontend e da CLI do Tauri
npm run tauri dev      # app em modo de desenvolvimento (recarrega ao salvar)
npm run tauri build    # gera o instalador NSIS em src-tauri/target/release/bundle/nsis/
```

`npm run tauri build` gera também os artefatos assinados do atualizador (`bundle.createUpdaterArtifacts`) e por isso precisa da chave privada (veja [Como publicar um release](#como-publicar-um-release)). Sem ela, gere só o instalador com:

```sh
npm run tauri build -- --config "{\"bundle\":{\"createUpdaterArtifacts\":false}}"
```

`npm run dev` sozinho sobe só o frontend em http://localhost:1420. Fora do Tauri, o app usa **dados simulados** (dois aparelhos online e uma TV desligada), útil para mexer na interface sem uma Roku na rede. Nesse modo as configurações ficam no `localStorage` e o "Automático" segue o idioma do navegador.

### Testes

```sh
npm run check                      # svelte-check + TypeScript
node --test src/lib/links.test.mjs # parser de links do YouTube
node --test src/lib/macro-steps.test.mjs # gravação e validação de macros
cd src-tauri && cargo test         # backend Rust (parsing de XML, validação, SSDP, WOL, configurações, i18n)
```

Há também um teste manual de descoberta na rede real, ignorado por padrão: `cargo test discover_live -- --ignored --nocapture`.

### Notificações em desenvolvimento

O Windows identifica cada notificação pelo app que a enviou (AUMID). O app instalado (NSIS) tem essa identidade e as notificações aparecem como **RokuDeck**, com o ícone. Rodando de `target/debug` ou `target/release` (`npm run tauri dev`), não há identidade registrada: o plugin usa a do PowerShell, então elas aparecem como **Windows PowerShell**, sem o ícone. Para conferir a aparência final, teste com o instalador.

### Antivírus e `build-override`

Alguns antivírus (o Kaspersky, por exemplo) apagavam os *build scripts* compilados em release, logo após o link, por falso positivo, e a compilação falhava com `Acesso negado (os error 5)`. Por isso o `src-tauri/Cargo.toml` tem:

```toml
[profile.release.build-override]
debug = true
```

Compilar os build scripts com informação de depuração evita o problema e não muda o executável final.

### Como publicar um release

1. Atualize a versão nos três lugares (`package.json`, `src-tauri/Cargo.toml` e `src-tauri/tauri.conf.json`, além dos lockfiles) com um comando só:

   ```sh
   npm run version:bump -- 0.2.0
   ```

   O mesmo comando regenera o [`CHANGELOG.md`](CHANGELOG.md) com o [git-cliff](https://git-cliff.org) (config em `cliff.toml`), agrupando os commits desde a última tag sob a versão nova. Por isso os commits seguem o [Conventional Commits](https://www.conventionalcommits.org/pt-br/) (`feat:`, `fix:`, `docs:`… com `(#N)` da issue). Para só atualizar o changelog: `npm run changelog`.

2. Faça o commit e crie a tag `vX.Y.Z` (a mesma versão):

   ```sh
   git commit -am "chore: versão 0.2.0"
   git tag v0.2.0
   git push origin main v0.2.0
   ```

3. O workflow **Release** (`.github/workflows/release.yml`) compila, assina os artefatos do atualizador e cria um release em **rascunho**, com as notas da versão geradas pelo git-cliff a partir dos commits, e com o instalador (`RokuDeck_X.Y.Z_x64-setup.exe`), a assinatura (`.sig`), o executável avulso e o `latest.json`.
4. Revise o rascunho e clique em **Publish release**. **Só então** os usuários recebem a atualização: o app consulta `https://github.com/Nukeer/rokudeck/releases/latest/download/latest.json`, que sempre aponta para o último release **publicado** (rascunhos e pré-releases são ignorados).

**Chave de assinatura das atualizações.** O app só instala atualizações assinadas com a chave privada do projeto; a chave pública correspondente está em `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). A chave privada fica **fora do repositório**: no computador do mantenedor (`~/.tauri/rokudeck.key`) e no secret `TAURI_SIGNING_PRIVATE_KEY` do GitHub (sem senha, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` vazio). **Guarde uma cópia de segurança dela**: se ela for perdida, as versões já instaladas não conseguem mais se atualizar (será preciso gerar outra chave e reinstalar manualmente). Nunca faça commit da chave privada. Para um build assinado local, defina `TAURI_SIGNING_PRIVATE_KEY` (caminho ou conteúdo da chave) e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""` só no comando do build.

## Como funciona

```mermaid
flowchart LR
  UI["Frontend<br/>Svelte 5 + TypeScript"] -- "invoke()" --> CMD["Comandos Tauri<br/>(commands.rs)"]
  CMD --> ECP["Cliente ECP<br/>(ecp.rs)"]
  CMD --> DISC["Descoberta<br/>(discovery.rs)"]
  CMD --> WOL["Wake-on-LAN<br/>(wol.rs)"]
  CMD --> KNOWN["Dispositivos conhecidos<br/>(known.rs)"]
  UI -- "invoke() + evento settings-changed" --> SET["Configurações<br/>(settings.rs)"]
  ECP -- "HTTP :8060" --> ROKU[("Roku")]
  DISC -- "SSDP 239.255.255.250:1900<br/>+ varredura TCP :8060" --> ROKU
  WOL -- "UDP broadcast :9 / :7" --> ROKU
  KNOWN --> FILE[("known_devices.json")]
  SET --> SFILE[("settings.json")]
```

- O **frontend** (Svelte 5, Tailwind v4) guarda o estado em `stores.svelte.ts`, consulta o status periodicamente e chama o backend com `invoke()`.
- O **backend** em Rust expõe comandos Tauri que validam as entradas e falam com a Roku pelo ECP (HTTP na porta 8060, respostas em XML).
- A **descoberta** junta SSDP e a varredura TCP e remove duplicatas pelo número de série.
- Os **dispositivos conhecidos** (nome, modelo, último IP e MACs) ficam em `known_devices.json` na pasta de dados do app, para mostrar TVs desligadas e acordá-las por Wake-on-LAN.
- As **configurações** (por enquanto, o idioma) ficam em `settings.json` na mesma pasta. O backend é a fonte da verdade: o frontend lê com `get_settings`, altera com `update_settings` (um *patch* JSON mesclado e validado) e acompanha o evento `settings-changed`. Os textos estão em `src/lib/i18n/` (frontend) e `src-tauri/src/i18n.rs` (mensagens de erro e bandeja).
- Os **timers de desligar** ativos ficam em `sleep_timers.json` e voltam ao reabrir o app (um timer que vence com o app fechado não é disparado depois; a interface avisa uma vez). O **uso do controle parental** fica em `parental_usage.json`, gravado também ao encerrar o app (Sair, desligamento ou saída do Windows).
- O **histórico de uso** fica em `usage_history.json` (dia → TV → app → segundos e segundos reproduzindo), gravado no máximo a cada ~60 s e ao encerrar o app; dias além do prazo escolhido são apagados.
- Favoritos e a última TV usada ficam no `localStorage` do WebView.

### Estrutura do projeto

```
rokudeck/
├── src/                    # frontend
│   ├── App.svelte          # layout, abas e atalhos de teclado
│   └── lib/
│       ├── api.ts          # chamadas ao backend (e dados simulados fora do Tauri)
│       ├── stores.svelte.ts# estado, polling, favoritos
│       ├── settings.svelte.ts # configurações (espelho do backend)
│       ├── i18n/           # dicionários pt-BR e en, t() e tn()
│       ├── links.ts        # parser de links do YouTube
│       └── components/     # controle remoto, prévia, apps, busca, canais...
│           └── settings/   # tela de Configurações (uma seção por arquivo)
├── src-tauri/              # backend Rust
│   ├── src/
│   │   ├── lib.rs          # inicialização e registro dos comandos
│   │   ├── commands.rs     # comandos expostos ao frontend
│   │   ├── settings.rs     # configurações (settings.json) e evento settings-changed
│   │   ├── i18n.rs         # mensagens em português e inglês
│   │   ├── tray.rs         # ícone e menu da bandeja
│   │   ├── updater.rs      # atualização automática (GitHub Releases)
│   │   ├── diagnostics.rs  # log em arquivo, panics e exportação dos logs (.zip)
│   │   ├── notifications.rs # notificações do Windows e monitor (TV ligou, programa)
│   │   ├── storage.rs      # arquivos JSON na pasta de dados (gravação atômica)
│   │   ├── ecp.rs          # cliente ECP, validação e parsing de XML
│   │   ├── ecp2.rs         # tempo real via ECP-2 (WebSocket, experimental; ver docs/ecp2.md)
│   │   ├── discovery.rs    # SSDP + varredura da porta 8060
│   │   ├── known.rs        # dispositivos conhecidos (known_devices.json)
│   │   ├── macros.rs       # macros de teclas (validação e execução)
│   │   ├── schedules.rs    # agendamentos (ligar, desligar, abrir app/canal em horários)
│   │   ├── history.rs      # histórico de uso (tempo por dia, TV e app; CSV)
│   │   └── wol.rs          # Wake-on-LAN
│   ├── icons/
│   └── tauri.conf.json
└── docs/screenshots/
```

## Segurança e privacidade

- O controle das TVs fica todo na **rede local**: o app não tem conta nem telemetria. A única conexão externa é a verificação de atualizações no GitHub (`latest.json` e, ao atualizar, o instalador), que pode ser desligada em **Configurações › Atualizações**. A assinatura do instalador baixado é verificada com a chave pública embutida no app antes de instalar.
- O backend **valida tudo que vem da interface** antes de montar uma URL: o IP precisa ser um IPv4 válido, as teclas vêm de uma lista fechada, IDs de app, canais, tipos de mídia e `contentId` têm formato e tamanho restritos, e textos de busca são codificados. Assim a interface não consegue fazer o app acessar endereços arbitrários.
- Os endereços MAC usados no Wake-on-LAN ficam só no backend e no arquivo local `known_devices.json`.
- O **histórico de uso** (desligado por padrão) fica só no arquivo local `usage_history.json` e nunca sai do PC; o CSV só é gerado quando você clica em **Exportar CSV**.
- A **API local** e o **MQTT** vêm desligados. A API só escuta em `127.0.0.1`, a não ser que você ative o acesso pela rede local (HTTP sem criptografia: só em redes de confiança); toda rota exige o token (`Authorization: Bearer`, comparado em tempo constante), falhas repetidas de autenticação bloqueiam o IP por um minuto e pedidos vindos de páginas no navegador (`Origin`) são recusados, sem CORS. Os comandos recebidos pela API ou pelo MQTT passam pela mesma validação da interface. O token e a senha do MQTT ficam em `settings.json` neste PC (sem criptografia) e nunca vão para os logs.

## Aviso legal

O RokuDeck é um projeto independente e não oficial. Não é afiliado, patrocinado nem endossado pela Roku, Inc. "Roku" é marca registrada da Roku, Inc.

## Licença

[MIT](LICENSE) © 2026 Nukeer
