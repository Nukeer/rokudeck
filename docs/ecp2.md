# ECP-2: eventos em tempo real (experimental)

O RokuDeck normalmente descobre o que a TV está fazendo **perguntando** (polling HTTP do ECP
clássico: `query/active-app`, `query/media-player`, `query/device-info`), a cada segundo para o
dispositivo selecionado. Com **Configurações › Tempo real (ECP-2)** ligado, ele também abre uma
conexão WebSocket com cada dispositivo conhecido e **recebe** da TV, na hora, as mudanças de app,
reprodução e energia. É experimental e vem desligado.

Como ligar e o que aparece na interface: [guia de uso](guia.md#tempo-real-ecp-2) ([English](guide.md#real-time-ecp-2)).

## O que é o ECP-2

O ECP-2 é o protocolo que o app móvel oficial da Roku usa. **A Roku não o documenta**; tudo aqui vem
de projetos de código aberto e artigos que fizeram engenharia reversa do app (fontes no fim) e foi
conferido numa Roku TV real (somente leitura).

| Item | Valor |
|------|-------|
| URL | `ws://<ip>:8060/ecp-session` |
| Subprotocolo | `ecp-2` (cabeçalho `Sec-WebSocket-Protocol`) |
| Formato | mensagens de texto JSON; valores sempre como string |
| Funciona com "Controle por apps móveis" limitado | sim, segundo as fontes (o HTTP responde 403 nesse modo) |

### Autenticação (desafio/resposta)

Logo após abrir a conexão, a TV envia:

```json
{"notify":"authenticate","param-challenge":"AyCBTDxA6o3v+UjUSYRb1g==","param-methods":["client-id","jwt"],"timestamp":"512176.190"}
```

O cliente responde com `base64(SHA1(desafio + CHAVE))`, usando o desafio **como texto** (sem
decodificar o base64). `CHAVE` é uma constante pública, igual em todas as TVs (não é um segredo por
dispositivo nem uma credencial do usuário), publicada pelas fontes abaixo:
`F3A278B8-1C6F-44A9-9D89-F1979CA4C6F1`.

```json
{"request":"authenticate","request-id":"1","param-response":"SaCJPcD5cKOGN7LAbeht+IjxkXs="}
{"response":"authenticate","response-id":"1","status":"200","status-msg":"OK"}
```

O par acima (desafio → resposta) é o vetor de teste publicado em `juangom/roku_remote` e é
verificado em `ecp2::tests::auth_response_matches_published_vector`. Requisições antes da
autenticação recebem `401 Unauthorized`.

### Requisições e respostas

```json
{"request":"query-media-player","request-id":"3"}
{"content-data":"<base64 do XML>","content-type":"text/xml; charset=\"utf-8\"","response":"query-media-player","response-id":"3","status":"200","status-msg":"OK"}
```

`content-data` é o mesmo XML do ECP HTTP (`/query/media-player`, `/query/active-app`,
`/query/device-info`), em base64 — por isso o RokuDeck reaproveita os parsers de `ecp.rs`.
Requisição desconhecida: `{"status":"404","status-msg":"Not Found"}`.

### Eventos

Assinatura (a TV respondeu `202 Accepted` ou `200 OK` nos testes):

```json
{"request":"request-events","request-id":"2","param-events":"+power-mode-changed,+media-player-state-changed,+plugin-ui-run,+plugin-ui-exit,+tvinput-ui-run,+tvinput-ui-exit,+screensaver-run,+screensaver-exit,+tv-channel-changed"}
```

Eventos chegam como `notify`, com parâmetros `param-*`:

```json
{"notify":"power-mode-changed","param-power-mode":"power-on","timestamp":"843087.742"}
{"notify":"power-mode-changed","param-power-mode":"display-off","timestamp":"843094.468"}
```

Nomes de eventos conhecidos (das fontes): `power-mode-changed`, `media-player-state-changed`,
`plugin-ui-run`, `plugin-ui-exit`, `tvinput-ui-run`, `tvinput-ui-exit`, `tv-input-changed`,
`screensaver-run`, `screensaver-exit`, `tv-channel-changed`, `volume-changed`, `textedit-*`,
`device-name-changed` e outros. Como o conteúdo exato da maioria dos eventos não está documentado,
o RokuDeck **não depende dele**: a cada evento relevante (agrupando rajadas de 250 ms) ele relê
`query-active-app` e `query-media-player` pela própria conexão. Só o `param-power-mode` é usado
diretamente (`power-on` → `PowerOn`, `display-off` → `DisplayOff`).

## Como o RokuDeck usa (`src-tauri/src/ecp2.rs`)

- **Só leitura.** Tudo o que é enviado está em `ALLOWED_REQUESTS`: `authenticate`,
  `request-events`, `query-device-info`, `query-active-app`, `query-media-player`. Teclas, launch,
  entradas e energia continuam pelo ECP HTTP de sempre; nada disso passa pelo ECP-2.
- **Uma conexão por dispositivo conhecido** (`known_devices.json`, IP válido). A lista é conferida a
  cada 15 s; IP mudou → fecha e reconecta.
- **Reconexão com backoff:** 2 s, 4 s, 8 s ... até 120 s; volta a 2 s depois de uma conexão que
  chegou a autenticar.
- **Heartbeat:** ping WebSocket a cada 15 s; sem receber nada (nem pong) por 40 s, a conexão é
  considerada morta e reaberta.
- **Encerramento limpo:** desligar a opção (ou sair do app) envia o frame Close.
- **Eventos para o frontend:**
  - `realtime-status-changed`: lista completa `[{ serial, name, state: "connecting" | "connected" | "fallback", failures }]`
    (vazia com a opção desligada); comando `get_realtime_status` devolve a mesma lista.
  - `device-status-changed`: `{ serial, status }`, com o mesmo `DeviceStatus` de `get_status`
    (`limited` vem sempre `false`; o frontend mantém o valor do polling).
- **Frontend** (`src/lib/realtime.svelte.ts`, `src/lib/realtime-policy.ts`): enquanto o dispositivo
  selecionado está `connected`, o polling dele cai de 1 s para ~5 s (rede de segurança); os demais
  continuam como antes (5 s / 30 s com erros). Caiu a conexão → volta a 1 s no próximo segundo.
  Status recebido é aplicado na hora. Indicador "tempo real" por dispositivo na lista.

## Teste ao vivo

Teste manual, só leitura, contra uma TV da rede:

```
cd src-tauri
ROKUDECK_ECP2_IP=192.168.x.y ROKUDECK_ECP2_SECS=60 cargo test ecp2::tests::live -- --ignored --nocapture
```

Verificado numa Roku TV (dez/2026): handshake com subprotocolo `ecp-2`, autenticação `200`,
`request-events` → `202 Accepted` (ou `200 OK`), `query-media-player`, `query-active-app` e
`query-device-info` → `200` com XML em base64, requisição inexistente → `404`, ping do cliente
respondido com pong, a própria TV também envia pings, e a conexão ficou estável por 5 minutos sem
tráfego. Os eventos só chegam quando algo muda na TV (app aberto/fechado,
play/pause, liga/desliga); nos testes, sem ninguém usando a TV, nenhum evento chegou.

## Limitações

- Protocolo não oficial: a Roku pode mudar ou fechar o ECP-2 numa atualização. Sem conexão, o app
  volta sozinho ao polling normal — nada deixa de funcionar.
- O formato dos eventos além de `authenticate` e `power-mode-changed` não está documentado; por isso
  cada evento só dispara uma releitura.
- A posição do vídeo continua vindo do polling (a cada ~5 s no selecionado) e é interpolada na tela.
- O RokuDeck não usa os outros recursos do ECP-2 (microfone, áudio no fone, comandos).

## Fontes

- juangom/roku_remote — `docs/ECP2_PROTOCOL.md` (URL, subprotocolo, autenticação com vetor de teste,
  formato de requisição/resposta, `request-events`): <https://github.com/juangom/roku_remote>
- st4rburn/ECP2 (Python, MIT) — `ecp2.py`, lista de eventos conhecidos e cliente com assinatura:
  <https://github.com/st4rburn/ECP2>
- michelhilg/philco-roku-macos (Swift, MIT) — `RokuConnection.swift`, `request-events` com
  `param-events` "+evento,...", tratamento de `notify`: <https://github.com/michelhilg/philco-roku-macos>
- Scott Driggers, "Building Roam (A Roku Remote)" — handshake, mensagens capturadas e
  `query-media-player` pelo WebSocket: <https://scottdriggers.com/blog/how-i-built-roam/>
- jcarbaugh/python-roku, issue #13 — captura com `power-mode-changed` (`power-on` / `display-off`):
  <https://github.com/jcarbaugh/python-roku/issues/13>
- krisives/roku-cli — resumo do ECP-2 e do modo limitado: <https://codeberg.org/krisives/roku-cli>
- Documentação oficial do ECP (HTTP), para os XML reaproveitados:
  <https://developer.roku.com/docs/developer-program/dev-tools/external-control-api.md>
