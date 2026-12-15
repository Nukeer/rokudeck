# Integrações: API local e MQTT

O RokuDeck pode ser controlado por scripts e sistemas de automação residencial
(Home Assistant, Node-RED, openHAB...) de duas formas, **ambas desligadas por
padrão** e configuradas em **Configurações › API local (HTTP)** e
**Configurações › MQTT / Home Assistant**:

- **API local**: HTTP/JSON neste computador, protegida por um token.
- **MQTT**: o RokuDeck publica o estado das TVs num broker MQTT, recebe
  comandos e (opcional) anuncia as TVs ao Home Assistant.

As duas só funcionam com o RokuDeck aberto (pode ficar na bandeja) e usam as
mesmas regras do app: teclas de uma lista fechada, ids de app e de macro com
formato restrito e só TVs que o RokuDeck já conhece (já encontradas na rede).

Onde ficam as opções na interface: [guia de uso](guia.md#api-local-http-e-mqtt--home-assistant).
English summary: [below](#english) (see also the [user guide](guide.md#local-api-http-and-mqtt--home-assistant)).

## API local

### Ativar

1. Ligue **API local (HTTP)**. Na primeira vez, o RokuDeck gera um **token**
   aleatório (32 bytes, base64url).
2. Copie o token (botão **Copiar**). **Gerar novo token** invalida o anterior
   na hora.
3. Por padrão a API só aceita conexões **deste computador**
   (`127.0.0.1:8765`). **Aceitar conexões da rede local** abre a porta em todas
   as interfaces (`0.0.0.0`): qualquer aparelho da rede com o token poderá
   controlar as TVs. A conexão **não é criptografada** (HTTP); use só em redes
   de confiança e, se preciso, libere a porta no Firewall do Windows.

O estado aparece no cartão: **No ar** (com o endereço), **Erro** (por exemplo
"Porta 8765 em uso por outro programa"; o RokuDeck tenta de novo a cada 30 s)
ou **Desligada**.

### Autenticação e limites

- Toda rota (inclusive `/api/v1/health` e caminhos inexistentes) exige o
  cabeçalho `Authorization: Bearer <token>`. Sem ele, ou com token errado:
  `401 unauthorized`.
- Depois de **10 falhas** de autenticação em 60 s, o IP recebe
  `429 too_many_attempts` até a janela de 60 s acabar.
- Pedidos com cabeçalho `Origin` (feitos por páginas abertas no navegador)
  recebem `403 forbidden`, e a API não envia cabeçalhos CORS: um site não
  consegue usar a API, nem por *DNS rebinding*.
- Corpo de no máximo 4 KiB (`413`), em JSON, sem campos desconhecidos (`400`).
- O token nunca vai para os logs e sai mascarado (`***`) no `.zip` de
  **Configurações › Diagnóstico › Exportar logs**.

### Respostas

JSON em *camelCase*. Comandos bem-sucedidos devolvem `{"ok": true}`. Erros:

```json
{ "error": "unknown_device", "message": "Unknown device: X123" }
```

| HTTP | `error` | Quando |
| --- | --- | --- |
| 400 | `invalid_request`, `invalid_body` | tecla fora da lista, id inválido, JSON inválido |
| 401 | `unauthorized` | token ausente ou errado |
| 403 | `forbidden` | pedido de navegador (`Origin`) |
| 404 | `unknown_device`, `unknown_macro`, `not_found` | serial, macro ou rota desconhecidos |
| 409 | `macros_disabled`, `macro_running`, `cannot_wake` | macros desligadas, TV já executando uma macro, sem MAC para Wake-on-LAN |
| 413 | `invalid_body` | corpo maior que 4 KiB |
| 429 | `too_many_attempts` | muitas falhas de autenticação |
| 502 | `tv_unreachable`, `tv_forbidden`, `tv_error` | a TV não respondeu ou recusou (controle por apps limitado) |

As mensagens (`message`) são sempre em inglês, para scripts.

### Rotas

Nos exemplos, `TOKEN` é o token copiado e `X00400ABCDEF` é o serial da TV
(veja em `GET /api/v1/devices`).

```bash
TOKEN="cole-o-token-aqui"
API="http://127.0.0.1:8765/api/v1"
```

#### `GET /api/v1/health`

```bash
curl -H "Authorization: Bearer $TOKEN" $API/health
# {"ok":true,"version":"0.3.0"}
```

#### `GET /api/v1/devices`

TVs conhecidas; `online` indica se respondeu agora (até ~1,5 s por TV).

```bash
curl -H "Authorization: Bearer $TOKEN" $API/devices
```

```json
[
  {
    "serial": "X00400ABCDEF",
    "displayName": "TV da Sala",
    "name": "TV da Sala",
    "model": "50U6125",
    "isTv": true,
    "ip": "192.168.1.20",
    "online": true
  }
]
```

#### `GET /api/v1/devices/{serial}/status`

Mesmo estado mostrado no app. TV sem resposta: `online: false`, `power: "off"`.

```bash
curl -H "Authorization: Bearer $TOKEN" $API/devices/X00400ABCDEF/status
```

```json
{
  "serial": "X00400ABCDEF",
  "online": true,
  "power": "on",
  "powerMode": "PowerOn",
  "app": "Netflix",
  "appId": "12",
  "playing": true,
  "playerState": "play",
  "positionMs": 2530000,
  "durationMs": 7201000,
  "limited": false
}
```

#### `POST /api/v1/devices/{serial}/keypress`

`key`: uma tecla do ECP — `Home`, `Back`, `Select`, `Up`, `Down`, `Left`,
`Right`, `Play`, `Rev`, `Fwd`, `InstantReplay`, `Info`, `Backspace`, `Search`,
`Enter`, `FindRemote`, `VolumeUp`, `VolumeDown`, `VolumeMute`, `PowerOff`,
`PowerOn`, `Power`, `ChannelUp`, `ChannelDown`, `InputTuner`, `InputHDMI1` a
`InputHDMI4`, `InputAV1` (maiúsculas e minúsculas importam).

```bash
curl -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"key":"Home"}' $API/devices/X00400ABCDEF/keypress
```

#### `POST /api/v1/devices/{serial}/launch`

`appId`: id do app no Roku (ex.: `12` = Netflix, `837` = YouTube,
`tvinput.hdmi1`).

```bash
curl -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"appId":"837"}' $API/devices/X00400ABCDEF/launch
```

#### `POST /api/v1/devices/{serial}/power`

`state`: `"on"` (Wake-on-LAN + `PowerOn`, como o botão **Ligar**) ou `"off"`.

```bash
curl -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"state":"off"}' $API/devices/X00400ABCDEF/power
```

#### `POST /api/v1/devices/{serial}/macro`

`macroId`: id de uma macro salva (as macros precisam estar ativadas). Responde
assim que a macro começa; uma macro por TV de cada vez (`409 macro_running`).

```bash
curl -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"macroId":"m-noite"}' $API/devices/X00400ABCDEF/macro
```

No PowerShell, use `curl.exe` (não o alias `curl`) ou `Invoke-RestMethod`:

```powershell
$h = @{ Authorization = "Bearer $env:ROKUDECK_TOKEN" }
Invoke-RestMethod -Method Post -Headers $h -ContentType "application/json" `
  -Body '{"key":"Play"}' http://127.0.0.1:8765/api/v1/devices/X00400ABCDEF/keypress
```

## MQTT

### Configurar

Informe o **broker** (nome ou IP, sem `mqtt://`), a porta (1883; 8883 com
TLS), usuário e senha se o broker exigir, e ligue **Conectar ao broker**.
**Testar conexão** conecta com os dados salvos e desconecta. Se a conexão cair,
o RokuDeck tenta de novo sozinho (1 s, 2 s, 4 s... até 60 s).

A senha fica salva em `settings.json` neste computador (sem criptografia, como
as demais configurações) e nunca vai para os logs. No `.zip` de **Exportar logs**,
o usuário e a senha do broker saem mascarados (`***`).

### Tópicos

`<base>` é o **tópico base** (padrão `rokudeck`) e `<serial>` o serial da TV
(caracteres fora de `[A-Za-z0-9_-]` viram `_`).

| Tópico | Direção | Conteúdo |
| --- | --- | --- |
| `<base>/status` | RokuDeck → | `online` / `offline` (retido; `offline` também é o *last will*) |
| `<base>/<serial>/availability` | RokuDeck → | `online` / `offline` conforme a TV responde (retido) |
| `<base>/<serial>/state` | RokuDeck → | JSON igual ao de `GET .../status` (retido), publicado quando muda |
| `<base>/<serial>/command/key` | → RokuDeck | tecla (`Home`, `Play`...) |
| `<base>/<serial>/command/launch` | → RokuDeck | id do app (`12`) |
| `<base>/<serial>/command/power` | → RokuDeck | `on` / `off` (qualquer caixa) |
| `<base>/<serial>/command/macro` | → RokuDeck | id da macro |

O estado é lido a cada 5 s, só com o MQTT ligado e conectado. Comandos
inválidos são ignorados (e registrados no log).

```bash
mosquitto_sub -h broker -t 'rokudeck/#' -v
mosquitto_pub -h broker -t rokudeck/X00400ABCDEF/command/key -m Home
mosquitto_pub -h broker -t rokudeck/X00400ABCDEF/command/power -m off
```

### Home Assistant

Com **Home Assistant discovery** ligado, cada TV vira um dispositivo no Home
Assistant (integração MQTT) com:

- `sensor` **App** (app em primeiro plano);
- `binary_sensor` **Power** (ligada/desligada);
- `switch` **TV** (liga com Wake-on-LAN + `PowerOn`, desliga com `PowerOff`);
- `button` para Home, Back, OK, setas, Play/Pause, volume e mudo.

As configurações são publicadas retidas em
`homeassistant/<componente>/rokudeck_<serial>/<objeto>/config` e ficam
indisponíveis quando o RokuDeck fecha. Desligar o discovery (ou o MQTT) apaga
essas configurações do broker, removendo as entidades. O Home Assistant não
aceita `media_player` por MQTT discovery; por isso são usadas as entidades
acima.

## English

Both integrations are **off by default** and only run while RokuDeck is open
(the tray is fine).

**Local API** — HTTP/JSON on `127.0.0.1:8765` (or `0.0.0.0` when *Accept
connections from the local network* is on; plain HTTP, trusted networks only).
Every route requires `Authorization: Bearer <token>` (generated on first
enable, 32 random bytes; *Generate new token* revokes the old one). 10 failed
attempts in 60 s → `429`; requests with an `Origin` header → `403`; no CORS;
4 KiB body limit. The token is never logged and is masked (`***`) in the
**Export logs** zip. Routes:

| Method | Path | Body |
| --- | --- | --- |
| GET | `/api/v1/health` | |
| GET | `/api/v1/devices` | |
| GET | `/api/v1/devices/{serial}/status` | |
| POST | `/api/v1/devices/{serial}/keypress` | `{"key":"Home"}` |
| POST | `/api/v1/devices/{serial}/launch` | `{"appId":"12"}` |
| POST | `/api/v1/devices/{serial}/power` | `{"state":"on"}` / `{"state":"off"}` |
| POST | `/api/v1/devices/{serial}/macro` | `{"macroId":"..."}` |

```bash
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8765/api/v1/devices
curl -X POST -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"key":"Play"}' http://127.0.0.1:8765/api/v1/devices/X00400ABCDEF/keypress
```

Errors are `{"error": "<code>", "message": "<English text>"}` (see the table
above).

**MQTT** — availability on `<base>/status` (LWT) and
`<base>/<serial>/availability`, retained state JSON on `<base>/<serial>/state`,
commands on `<base>/<serial>/command/{key,launch,power,macro}` (plain-text
payload, same validation as the API). With *Home Assistant discovery*, retained
configs under `homeassistant/...` create a `sensor` (app), `binary_sensor`
(power), `switch` (power) and `button`s (remote keys); they are removed when
discovery or MQTT is turned off. The broker password is stored in
`settings.json` (not encrypted) and is never logged; the broker user name and
password are masked (`***`) in the **Export logs** zip.
