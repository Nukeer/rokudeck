# Testes de ponta a ponta (E2E)

Testes que abrem o **app de verdade** (build de debug) e o dirigem por WebDriver,
com [`tauri-driver`](https://crates.io/crates/tauri-driver) + `msedgedriver`
(WebView2), contra um **servidor ECP falso** em `127.0.0.1`. Nenhuma TV real é
contatada: o modo E2E substitui a descoberta na rede e o app se recusa a mandar
comandos para IPs fora do loopback.

```
e2e/
  fake-roku/server.mjs       servidor ECP falso (só node:http)
  fake-roku/server.test.mjs  testes do servidor falso
  harness.mjs                sobe servidor + tauri-driver + app; helpers
  specs/*.e2e.mjs            cenários (node:test + selenium-webdriver)
  artifacts/                 capturas/HTML/logs (gerado; fora do git)
```

## Cenários

| Arquivo | O que verifica |
| --- | --- |
| `01-onboarding` | 1ª execução: guia abre, o passo "Encontrar TVs" lista a TV falsa, concluir grava `onboarding.completed` |
| `02-controle` | TV aparece e é selecionada; "Agora" mostra app, título e posição (12:34 de 1:30:00); botões enviam `keypress`/`keydown`+`keyup`; abrir app pela aba Apps envia `launch` |
| `03-configuracoes` | idioma PT → EN muda os textos; ligar "Macros" persiste após recarregar |

Cada arquivo abre uma sessão própria: servidor falso numa porta livre, pasta de
dados temporária (com um `settings.json` inicial) e um processo do app.

## Ganchos de teste no app

Variáveis de ambiente lidas por `src-tauri/src/e2e.rs`. **Sem elas, nada muda.**

| Variável | Efeito |
| --- | --- |
| `ROKUDECK_E2E_DEVICES` | Lista `ip:porta` separada por vírgula (ex.: `127.0.0.1:18060`). A descoberta (SSDP + varredura da porta 8060) é trocada por essa lista e as chamadas ECP para esses IPs usam a porta dada. Só loopback (`127.0.0.0/8`) é aceito; com o modo ativo, qualquer IP fora do loopback é bloqueado. |
| `ROKUDECK_E2E_DATA_DIR` | Pasta usada no lugar da pasta de dados do app (`settings.json`, `known_devices.json`, histórico...) e do log (`<pasta>/logs`). |

O harness **não** define `WEBVIEW2_USER_DATA_FOLDER` nem `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`:
o msedgedriver usa esse mecanismo para ligar a depuração remota do WebView2, e
sobrescrevê-lo faz a sessão falhar com "DevToolsActivePort file doesn't exist".

## Rodando localmente (Windows)

Pré-requisitos (uma vez):

1. `cargo install tauri-driver --locked`
2. `msedgedriver.exe` com a **mesma versão** do runtime WebView2 (veja a versão em
   `edge://version` ou no registro, chave `EdgeUpdate\Clients\{F3017226-...}`),
   baixado do site oficial: <https://developer.microsoft.com/microsoft-edge/tools/webdriver/>.
   Deixe-o no `PATH` ou aponte `MSEDGEDRIVER` para ele.

Depois:

```powershell
npm ci
npm run test:e2e:build   # tauri build --debug --no-bundle (embute o frontend)
npm run test:e2e         # roda e2e/specs/*.e2e.mjs, um arquivo por vez
```

> Com antivírus que apaga build scripts (falso positivo), compile com
> `$env:CARGO_PROFILE_DEV_BUILD_OVERRIDE_DEBUG="true"` antes do build.

Variáveis opcionais do harness: `ROKUDECK_E2E_APP` (caminho do executável),
`TAURI_DRIVER` (caminho do tauri-driver), `TAURI_DRIVER_PORT` (padrão 4444),
`MSEDGEDRIVER` (passado como `--native-driver`).

Em caso de falha, `e2e/artifacts/<cenário>/` recebe a captura de tela, o HTML,
o log do servidor falso e o log do app.

### Só o servidor falso

```powershell
npm run fake-roku -- --port 18060           # sobe em 127.0.0.1:18060
node --test e2e/fake-roku/server.test.mjs   # testes do servidor
```

Para usar o app à mão contra ele (sem WebDriver):

```powershell
$env:ROKUDECK_E2E_DEVICES="127.0.0.1:18060"
$env:ROKUDECK_E2E_DATA_DIR="$env:TEMP\rokudeck-e2e"
.\src-tauri\target\debug\rokudeck.exe
```

Rotas de inspeção do servidor falso: `GET /__log` (requisições recebidas),
`GET /__state` e `POST /__reset`.

## CI

O workflow `.github/workflows/e2e.yml` (windows-latest) instala o `tauri-driver`
(em cache), pega o `msedgedriver` da versão do WebView2, faz o build de debug, roda
os cenários e, se falhar, publica `e2e/artifacts` como artefato `e2e-artifacts`.

**Situação atual: só sob demanda** (Actions › E2E › Run workflow). No runner do
GitHub a sessão não abre: o msedgedriver inicia o app com
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=... --remote-debugging-port=0`, espera 60 s
pelo arquivo `DevToolsActivePort` e desiste ("Failed to connect to msedge"). O app
sobe normalmente (o log mostra a descoberta da TV falsa), e as versões do
msedgedriver e do WebView2 batem (158.0.4370.61). Já descartado: versão do driver,
crash do app, `WEBVIEW2_USER_DATA_FOLDER`. Suspeitas e próximo passo:

1. o wry/Tauri define `AdditionalBrowserArguments` próprios e isso anula a variável
   de ambiente, então a porta de depuração nunca abre;
2. a pasta de dados do WebView2 fica onde o msedgedriver não procura.

Próximo passo: modo "attach": o harness abre o app com
`--remote-debugging-port=9222`, espera `http://127.0.0.1:9222/json/version` e
conecta o msedgedriver com `ms:edgeOptions.debuggerAddress`. Se a porta nunca
abrir, a correção é no app (só no modo E2E, acrescentar a porta aos argumentos do
WebView2). Acompanhe na issue #19.

O teste do servidor falso (`e2e/fake-roku/server.test.mjs`) roda no CI normal.
