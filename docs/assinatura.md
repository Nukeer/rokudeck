# Assinatura de código do RokuDeck (issue #15)

Hoje o instalador (`RokuDeck_X.Y.Z_x64-setup.exe`) e o executável avulso
(`rokudeck_windows_x64.exe`) saem **sem assinatura Authenticode**. Por isso o Windows
SmartScreen mostra o aviso "O Windows protegeu o computador" e o README ensina a clicar em
**Mais informações › Executar assim mesmo**.

Este documento compara as opções gratuitas ou baratas para assinar, recomenda uma e lista o
que o mantenedor precisa fazer. O `release.yml` já está preparado para as duas opções, mas
**nada muda enquanto a variável `SIGNING_PROVIDER` não for criada** (veja
[Como a preparação fica desligada](#como-a-preparação-fica-desligada)).

> Não confundir com a assinatura do **updater** (arquivo `.sig`, chave minisign em
> `TAURI_SIGNING_PRIVATE_KEY`). Ela continua existindo e é independente: garante ao app
> instalado que a atualização veio de nós. A Authenticode serve ao Windows (SmartScreen,
> antivírus, "Editor verificado" no UAC).

## Opções

| | SignPath Foundation | Azure Artifact Signing (ex-Trusted Signing) |
|---|---|---|
| Custo | Grátis para projetos de código aberto | Plano Basic US$ 9,99/mês (5.000 assinaturas), cobrado a partir da criação da conta, sem pró-rata; exige assinatura Azure paga (não vale conta gratuita/trial) |
| Quem aparece como editor | **SignPath Foundation** (o certificado é emitido para a fundação, não para o projeto) | O nome validado (pessoa física ou empresa) |
| Quem pode usar | Projetos com licença OSI (somos MIT), sem código proprietário, mantidos, já lançados, com build automatizado e verificável no GitHub Actions em runners hospedados pelo GitHub | Pessoa física: **apenas EUA ou Canadá**. Empresa: EUA, Canadá, UE, Reino Unido, Austrália, Nova Zelândia, Japão, Coreia do Sul, Singapura, Suíça, Noruega e Israel. **Brasil não está na lista** |
| Validação | Pedido avaliado pela SignPath (aceite a critério deles); equipe com MFA; seção "Code signing policy" no site/README | Validação de identidade (documento + selfie via Microsoft Entra Verified ID, ou documentos da empresa); 1 a 30 dias úteis |
| Como assina | Fora do runner: o workflow envia o binário ao SignPath, alguém **aprova manualmente** cada pedido, e o binário assinado volta ao workflow | Dentro do build: `bundle.windows.signCommand` chama o `artifact-signing-cli` para cada arquivo |
| Integração com o Tauri | Indireta (o Tauri não sabe que houve assinatura; o workflow refaz o `.sig` e o `latest.json`) | Nativa (o Tauri assina exe, desinstalador e instalador e só depois gera o `.sig`) |
| SmartScreen | Assinatura reduz o aviso, mas a reputação ainda se acumula com downloads | Igual: certificado não-EV, reputação se acumula com downloads |

### Recomendação

**SignPath Foundation.** O Azure Artifact Signing, que seria a integração mais simples com o
Tauri, não aceita pessoas físicas fora dos EUA/Canadá nem empresas do Brasil, e ainda custa
US$ 9,99/mês. O SignPath é gratuito para projetos MIT públicos que já compilam no GitHub
Actions, que é exatamente o nosso caso. O custo é operacional: cada release exige **duas
aprovações manuais** no SignPath (uma para o exe do app, outra para o instalador; veja
abaixo por quê) e o editor exibido é "SignPath Foundation".

O caminho Azure fica pronto no workflow para o caso de o projeto passar a ter uma empresa ou
um mantenedor elegível.

## Como funciona no `release.yml`

### Caminho SignPath (`SIGNING_PROVIDER=signpath`)

O SignPath assina fora do runner, então não dá para usar o `signCommand`. O instalador NSIS
também não é um formato que o SignPath consiga abrir para assinar o exe de dentro dele. Por
isso o fluxo tem duas rodadas:

1. `tauri build --bundles nsis` normal. Ele "carimba" o `rokudeck.exe` com o tipo de pacote
   (NSIS), o que o updater usa.
2. O `rokudeck.exe` vai para o SignPath (artefato `rokudeck-exe-unsigned`) e volta assinado
   para `src-tauri/target/release/`. O workflow confere com `Get-AuthenticodeSignature`.
3. `tauri bundle --bundles nsis --no-binary-patching` empacota o exe assinado. O
   `--no-binary-patching` impede que o Tauri carimbe o exe de novo, o que reescreveria o
   arquivo e invalidaria a assinatura.
4. O instalador vai para o SignPath (artefato `rokudeck-setup-unsigned`) e volta assinado.
5. **A assinatura do updater é refeita** com `tauri signer sign --app-version <versão>`
   sobre o instalador já assinado. A ordem importa: a Authenticode altera os bytes do
   instalador, então o `.sig` gerado pelo `tauri bundle` deixa de valer.
6. `scripts/updater-json.mjs` gera o `latest.json` (mesmo formato do tauri-action, com as
   chaves `windows-x86_64` e `windows-x86_64-nsis`) e o workflow cria o release **rascunho**
   com os mesmos quatro assets de hoje: instalador, `.sig`, `latest.json` e
   `rokudeck_windows_x64.exe` (o exe assinado).

As configurações de artefato que o SignPath precisa estão em
`.signpath/artifact-configurations/` (uma para o exe, outra para o instalador). Elas
restringem `product-name=RokuDeck` e `product-version=<versão>`, valor que o workflow manda
no parâmetro `version`.

### Caminho Azure (`SIGNING_PROVIDER=azure`)

Um passo antes do tauri-action instala o `artifact-signing-cli` (`cargo install`) e gera
`src-tauri/tauri.windows.conf.json`, que o Tauri mescla sozinho no Windows:

```json
{ "bundle": { "windows": { "signCommand": "artifact-signing-cli -e <endpoint> -a <conta> -c <perfil> -d RokuDeck %1" } } }
```

O `tauri build` então assina o exe do app, o desinstalador, os plugins do NSIS e o
instalador, e **só depois** gera o `.sig` do updater, ou seja, o `.sig` já cobre o
instalador assinado. O passo do tauri-action não muda. As credenciais
(`AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID`) vão para o ambiente do job e
continuam mascaradas no log.

### Como a preparação fica desligada

- Sem a variável de repositório `SIGNING_PROVIDER`, os passos novos têm `if` falso e são
  pulados. O passo do tauri-action ganhou só `if: vars.SIGNING_PROVIDER != 'signpath'`, que é
  verdadeiro quando a variável não existe. Nenhum `with`, `env` ou texto de release mudou,
  então o release sai igual ao de hoje.
- A única mudança fora dos passos condicionais é `permissions: actions: read`, que só dá ao
  token leitura de artefatos do próprio run (necessário para o SignPath baixar o binário).
- Com o provedor definido mas faltando algum secret/variável, o primeiro passo do caminho
  falha logo, com a lista do que falta, em vez de gerar um release meio assinado.

## O que o mantenedor precisa fazer

### SignPath Foundation (recomendado)

1. Ler os termos em <https://signpath.org/terms> e conferir os requisitos. Para o RokuDeck:
   - licença MIT (OSI) e sem componentes proprietários: ok;
   - build automatizado no GitHub Actions em `windows-latest` (runner hospedado): ok;
   - aprovação manual de cada release: será feita no SignPath;
   - MFA ativado no GitHub e no SignPath para todos da equipe;
   - o app não envia dados a terceiros (só fala com as TVs na rede local e com o GitHub para
     verificar atualizações), o que deve constar na política de privacidade/assinatura;
   - desinstalação disponível (o instalador NSIS registra o desinstalador): ok.
2. ~~Adicionar ao README e à página de download uma seção "Code signing policy".~~ **Feito:**
   a seção [Code signing policy](../README.md#code-signing-policy) está no `README.md` e no
   `README.en.md` (frase do SignPath.io/SignPath Foundation, papéis da equipe, política de
   privacidade e o build pelo GitHub Actions), e o aviso de "não assinado" do `releaseBody`
   aponta para ela.
3. Fazer o pedido em <https://signpath.org/apply>. Aguardar aceite.
   As respostas prontas estão em
   [Respostas para o formulário](#respostas-para-o-formulário-signpathorgapply).
4. No SignPath, depois do aceite:
   - instalar o GitHub App do SignPath no repositório, se for pedido;
   - criar (ou conferir) o projeto e a política de assinatura `release-signing` com
     aprovação manual e restrição de origem ao repositório `Nukeer/rokudeck`;
   - criar duas configurações de artefato colando os arquivos de
     `.signpath/artifact-configurations/` (`rokudeck-exe.xml` e `rokudeck-setup.xml`);
   - criar um usuário de CI (*CI user*) e gerar o token de API dele.
5. No GitHub, em **Settings › Secrets and variables › Actions**:

   | Tipo | Nome | Valor |
   |---|---|---|
   | Secret | `SIGNPATH_API_TOKEN` | token de API do usuário de CI do SignPath |
   | Variable | `SIGNPATH_ORGANIZATION_ID` | ID da organização no SignPath |
   | Variable | `SIGNPATH_PROJECT_SLUG` | slug do projeto (ex.: `rokudeck`) |
   | Variable | `SIGNPATH_SIGNING_POLICY_SLUG` | slug da política (ex.: `release-signing`) |
   | Variable | `SIGNPATH_ARTIFACT_CONFIG_EXE` | slug da configuração do exe |
   | Variable | `SIGNPATH_ARTIFACT_CONFIG_INSTALLER` | slug da configuração do instalador |
   | Variable | `SIGNING_PROVIDER` | `signpath` (**criar por último**: é o que liga tudo) |

6. Publicar uma versão normalmente (`npm run version:bump`, tag `v*`). Durante o workflow,
   aprovar no SignPath os dois pedidos (o workflow espera até 1 h por cada). Conferir o
   rascunho e publicar como hoje.
7. Atualizar o README (passo do SmartScreen) e a seção "Instalação" do `releaseBody`
   do tauri-action, se o caminho Azure for usado. No caminho SignPath o texto do release já
   sai sem o aviso de "não assinado".

#### Respostas para o formulário (signpath.org/apply)

Textos em inglês, prontos para colar. **Nome, e-mail e as caixas de seleção** (aceite dos
termos, MFA etc.) são pessoais e ficam com o mantenedor.

| Campo | Resposta |
|---|---|
| Project Name | `RokuDeck` |
| Repository URL | `https://github.com/Nukeer/rokudeck` |
| Homepage URL | `https://github.com/Nukeer/rokudeck` |
| Download URL | `https://github.com/Nukeer/rokudeck/releases` |
| Privacy Policy URL | `https://github.com/Nukeer/rokudeck/blob/main/README.en.md#privacy` |
| Tagline | `Open-source Windows remote control for Roku TVs on your local network.` |
| Category | `Utilities` (ou a opção mais próxima da lista) |
| Maintainer Type | `Individual` |
| Build System | `GitHub Actions` |

**Description:**

```text
RokuDeck is a free, open-source (MIT) Windows desktop app for controlling Roku TVs on the
local network. It discovers the TVs automatically and offers a remote control, app
launcher, keyboard input and macros, with optional integrations for home automation
(MQTT and a local HTTP API) that are off by default. It has no account, ads or telemetry:
it only talks to the TVs on the local network and to GitHub releases to check for updates,
which the user can turn off. It is built with Tauri 2 (Rust and TypeScript), and releases
are built from source by GitHub Actions on GitHub-hosted runners.
```

**Reputation** (modelo: preencher com números e links reais, sem arredondar para cima; se
algum item não existir, apagar a linha em vez de inventar):

```text
- GitHub: https://github.com/Nukeer/rokudeck - <N> stars, <N> forks, <N> watchers
- Downloads: <N> total downloads across <N> releases (GitHub Releases, since <month/year>)
- Releases: <N> releases since <month/year>, latest v<X.Y.Z>
- Mentions: <link to forum post / article / community thread, if any>
```

### Azure Artifact Signing (só se houver elegibilidade)

1. Assinatura Azure paga; registrar o provedor `Microsoft.CodeSigning`.
2. Criar a conta Artifact Signing (plano Basic) numa região suportada; anotar o endpoint
   (ex.: `https://eus.codesigning.azure.net`).
3. Fazer a validação de identidade (pública) e criar um perfil de certificado *Public Trust*.
4. Criar um App Registration (service principal) com segredo e dar a ele o papel
   **Artifact Signing Certificate Profile Signer** na conta.
5. No GitHub:

   | Tipo | Nome | Valor |
   |---|---|---|
   | Secret | `AZURE_CLIENT_ID` | client ID do App Registration |
   | Secret | `AZURE_CLIENT_SECRET` | segredo do App Registration |
   | Secret | `AZURE_TENANT_ID` | tenant ID |
   | Variable | `AZURE_SIGNING_ENDPOINT` | endpoint da região |
   | Variable | `AZURE_SIGNING_ACCOUNT` | nome da conta Artifact Signing |
   | Variable | `AZURE_SIGNING_PROFILE` | nome do perfil de certificado |
   | Variable | `SIGNING_PROVIDER` | `azure` (criar por último) |

6. Trocar, no `releaseBody` do `release.yml`, o item 2 da instalação (aviso de SmartScreen).

## Limitações conhecidas

- **SignPath: o desinstalador não é assinado.** O `uninstall.exe` é gerado dentro do
  `makensis` e só pode ser assinado por um `signCommand` síncrono, o que o SignPath
  Foundation não oferece. O exe do app, o executável avulso e o instalador saem assinados.
- **SignPath: duas aprovações por release** (exe e instalador), porque o exe precisa estar
  assinado antes de entrar no instalador.
- **SignPath: `--no-binary-patching`** só é seguro porque o exe já foi carimbado como NSIS na
  primeira rodada e só distribuímos NSIS. Se um dia houver MSI, será preciso um exe por tipo.
- **SmartScreen:** nenhuma das opções dá EV; o aviso pode aparecer nas primeiras semanas de
  uma versão nova até a reputação acumular.
- **O caminho não foi executado de ponta a ponta**, já que depende das contas. O YAML foi
  validado com o `actionlint`, e o `scripts/updater-json.mjs` foi testado localmente. Na
  primeira release assinada, conferir no rascunho: assinatura válida no instalador e no exe
  avulso (Propriedades › Assinaturas Digitais) e um update de teste a partir da versão
  anterior antes de publicar.

## Fontes

- SignPath Foundation, condições: <https://signpath.org/terms>
- SignPath, integração com GitHub Actions (runners hospedados, `upload-artifact` v4+,
  exemplo com a action v3): <https://docs.signpath.io/trusted-build-systems/github>
- Action `signpath/github-action-submit-signing-request` (entradas e saídas):
  <https://github.com/signpath/github-action-submit-signing-request>
- SignPath, sintaxe das configurações de artefato e parâmetros:
  <https://docs.signpath.io/artifact-configuration/syntax>
- Azure Artifact Signing, quickstart (países elegíveis, regiões/endpoints, validação):
  <https://learn.microsoft.com/azure/artifact-signing/quickstart>
- Azure Artifact Signing, FAQ (assinatura paga obrigatória, cobrança sem pró-rata, sem EV,
  SmartScreen): <https://learn.microsoft.com/azure/artifact-signing/faq>
- Azure Artifact Signing, preços: <https://azure.microsoft.com/pricing/details/artifact-signing/>
- Action `azure/artifact-signing-action`: <https://github.com/Azure/artifact-signing-action>
- Tauri, assinatura no Windows (`signCommand`, `artifact-signing-cli`):
  <https://v2.tauri.app/distribute/sign/windows/>
- Tauri CLI (`tauri bundle`, `--no-binary-patching`, `tauri signer sign --app-version`):
  <https://v2.tauri.app/reference/cli/> e `npx tauri bundle --help` (CLI 2.13)
- Código do bundler NSIS do Tauri (o que é assinado e em que ordem):
  <https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-bundler/src/bundle/windows/nsis/mod.rs>
