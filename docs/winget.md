# Publicar o RokuDeck no winget (issue #16)

Objetivo: permitir `winget install Nukeer.RokuDeck` e `winget upgrade Nukeer.RokuDeck`.

O que já está pronto neste repositório:

- `packaging/winget/manifests/n/Nukeer/RokuDeck/0.5.0/`: manifestos da v0.5.0 (schema
  1.12.0), na mesma estrutura de pastas do `microsoft/winget-pkgs`. Validados com
  `winget validate` (winget 1.30).
- `.github/workflows/winget.yml`: a cada release **publicado** envia um PR de atualização ao
  `winget-pkgs` com o [WinGet Releaser](https://github.com/vedantmgoyal9/winget-releaser).
  Fica desligado até existir o secret `WINGET_TOKEN`.

A **primeira** submissão tem de ser feita à mão: o WinGet Releaser (e o `wingetcreate update`)
só atualizam pacotes que já existem no `winget-pkgs`.

## Decisões dos manifestos

| Campo | Valor | Por quê |
|---|---|---|
| `PackageIdentifier` | `Nukeer.RokuDeck` | `Editor.Produto`, com o dono do repositório como editor |
| `InstallerType` | `nullsoft` | o Tauri gera instalador NSIS; o winget já usa `/S` para instalação silenciosa |
| `Scope` | `user` | sem bloco `bundle.windows.nsis` no `tauri.conf.json`, o instalador usa `currentUser`: instala em `%LOCALAPPDATA%\RokuDeck`, sem UAC (o manifesto do instalador pede `asInvoker`) |
| `UpgradeBehavior` | `install` | a versão nova instala por cima, no mesmo diretório e na mesma chave de registro |
| `ProductCode` | `RokuDeck` | o instalador grava em `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\RokuDeck`; é assim que o winget reconhece a instalação feita fora dele |
| `AppsAndFeaturesEntries.Publisher` | `rokudeck` | o Tauri usa o 2º segmento do `identifier` (`com.rokudeck.app`) quando não há `bundle.publisher` |
| Localidades | `en-US` (padrão) e `pt-BR` | textos tirados dos READMEs |

O app tem updater próprio. Quem instalar pelo winget também recebe o aviso de atualização
dentro do app, e as duas vias convivem: ambas rodam o mesmo instalador NSIS.

## Primeira submissão (manual)

Pré-requisitos: conta GitHub com MFA, ter aceitado o CLA da Microsoft (o bot pede no PR) e o
`wingetcreate` instalado:

```powershell
winget install Microsoft.WingetCreate
```

1. Conferir se a versão nos manifestos ainda é a última publicada. Se já saiu uma versão
   mais nova, gerar manifestos para ela antes (ver "Se a versão mudou" abaixo).
2. Validar de novo e testar a instalação a partir do manifesto local (isso instala o app):

   ```powershell
   winget validate --manifest packaging\winget\manifests\n\Nukeer\RokuDeck\0.5.0
   winget settings --enable LocalManifestFiles   # uma vez, como administrador
   winget install --manifest packaging\winget\manifests\n\Nukeer\RokuDeck\0.5.0
   winget uninstall Nukeer.RokuDeck
   ```

3. Criar um token GitHub (*classic*, escopo `public_repo`) para o `wingetcreate` abrir o PR.
4. Enviar:

   ```powershell
   wingetcreate submit --token <TOKEN> --prtitle "New package: Nukeer.RokuDeck version 0.5.0" packaging\winget\manifests\n\Nukeer\RokuDeck\0.5.0
   ```

   O `wingetcreate` cria (se faltar) o fork `Nukeer/winget-pkgs`, sobe os manifestos em
   `manifests/n/Nukeer/RokuDeck/0.5.0/` e abre o PR no `microsoft/winget-pkgs`.
5. Acompanhar o PR: a validação automática (instalação numa VM, varredura de antivírus)
   leva de minutos a horas; depois um moderador aprova. Responder se pedirem ajustes.
   Instalador sem assinatura é aceito, mas a issue #15 ajuda a evitar alertas.

### Se a versão mudou antes da primeira submissão

Copiar a pasta para a versão nova e trocar `PackageVersion`, `InstallerUrl`,
`InstallerSha256`, `ReleaseDate` e `ReleaseNotesUrl` nos quatro arquivos. O GitHub já
informa o SHA256 de cada asset, sem precisar baixar:

```powershell
gh api repos/Nukeer/rokudeck/releases/tags/vX.Y.Z -q '.assets[] | select(.name | endswith("setup.exe")) | .digest'
```

Ou baixando e calculando:

```powershell
gh release download vX.Y.Z -p "*setup.exe" -D $env:TEMP\rokudeck
(Get-FileHash $env:TEMP\rokudeck\RokuDeck_X.Y.Z_x64-setup.exe -Algorithm SHA256).Hash
```

Ou gerar tudo de novo com `wingetcreate new <url do setup.exe>`.

## Ligar a automação (depois que o pacote for aceito)

1. Garantir que o fork `Nukeer/winget-pkgs` existe (o `wingetcreate submit` cria). O
   WinGet Releaser usa o fork do dono do repositório (`fork-user` padrão).
2. Criar um token *classic* com escopo `public_repo` da conta `Nukeer` (pode ser o mesmo do
   passo 3 acima, mas um token dedicado é melhor).
3. Em **Settings › Secrets and variables › Actions**, criar o secret `WINGET_TOKEN` com ele.
4. Pronto: ao **publicar** o rascunho de um release (não pré-release), o `winget.yml` abre o
   PR com a versão nova. Para reenviar uma versão, use **Actions › WinGet › Run workflow**
   informando a tag.

Sem o secret o job só registra um aviso e termina verde. Releases gerados pelo próprio
`GITHUB_TOKEN` não disparam outros workflows, mas aqui quem publica é o mantenedor na
interface do GitHub, então o evento `release: published` dispara normalmente.

## Limitações

- O WinGet Releaser v2 está fixado por SHA, mas por dentro instala o `komac` com
  `cargo-binstall` a partir de `cargo-bins/cargo-binstall@main` (fora do nosso controle).
- Se a issue #15 trocar o editor da assinatura (ex.: "SignPath Foundation"), isso não afeta o
  manifesto; o `Publisher` de Apps & Features continua vindo do Tauri.
- Se algum dia o `tauri.conf.json` ganhar `bundle.publisher` ou `installMode: perMachine`,
  atualizar `AppsAndFeaturesEntries.Publisher` e `Scope` nos manifestos.

## Fontes

- Schema dos manifestos 1.12.0:
  <https://github.com/microsoft/winget-pkgs/tree/master/doc/manifest/schema/1.12.0>
- Como enviar pacotes ao winget-pkgs:
  <https://learn.microsoft.com/windows/package-manager/package/repository>
- Windows Package Manager Manifest Creator (`wingetcreate`):
  <https://github.com/microsoft/winget-create>
- WinGet Releaser: <https://github.com/vedantmgoyal9/winget-releaser>
- Template NSIS do Tauri (chave de desinstalação, modo por usuário, flags `/S` e `/P`):
  <https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi>
