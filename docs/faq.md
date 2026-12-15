# Perguntas frequentes

🇧🇷 Português | [🇺🇸 English](faq.en.md)

Problemas comuns e como resolvê-los. Para o uso de cada tela, veja o [guia](guia.md). Se nada aqui ajudar, abra uma [issue](https://github.com/Nukeer/rokudeck/issues) com os logs exportados (veja [Como exportar os logs](#como-exportar-os-logs-para-relatar-um-problema)).

- [O RokuDeck não encontra a minha TV](#o-rokudeck-não-encontra-a-minha-tv)
- [A TV aparece com “Acesso limitado” ou recusa comandos](#a-tv-aparece-com-acesso-limitado-ou-recusa-comandos)
- [O botão “Ligar” não liga a TV](#o-botão-ligar-não-liga-a-tv)
- [O Windows mostra “O Windows protegeu o computador”](#o-windows-mostra-o-windows-protegeu-o-computador)
- [O antivírus bloqueia ou apaga o RokuDeck](#o-antivírus-bloqueia-ou-apaga-o-rokudeck)
- [Os atalhos de teclado não funcionam](#os-atalhos-de-teclado-não-funcionam)
- [Tenho várias TVs. Como o RokuDeck lida com isso?](#tenho-várias-tvs-como-o-rokudeck-lida-com-isso)
- [As notificações não aparecem](#as-notificações-não-aparecem)
- [Como funcionam as atualizações?](#como-funcionam-as-atualizações)
- [Onde ficam os meus dados? Como recomeçar do zero?](#onde-ficam-os-meus-dados-como-recomeçar-do-zero)
- [Como exportar os logs para relatar um problema?](#como-exportar-os-logs-para-relatar-um-problema)
- [Fechei a janela e o RokuDeck continua rodando](#fechei-a-janela-e-o-rokudeck-continua-rodando)
- [O RokuDeck envia meus dados para algum lugar?](#o-rokudeck-envia-meus-dados-para-algum-lugar)

## O RokuDeck não encontra a minha TV

O RokuDeck procura as Rokus de duas formas ao mesmo tempo: pelo SSDP (um anúncio *multicast* que as Rokus respondem) e por uma varredura da porta 8060 na sub-rede local (os 254 endereços do seu `/24`). Se a lista fica vazia (“Nenhuma Roku encontrada”), confira nesta ordem:

1. **A TV está ligada** e conectada à rede (na Roku: **Configurações › Rede › Sobre**).
2. **Mesma rede.** O PC e a TV precisam estar no mesmo roteador e na mesma sub-rede. Não funcionam:
   - a **rede de convidados** do roteador, que costuma isolar os aparelhos;
   - **isolamento de clientes / AP isolation** ligado no Wi-Fi;
   - PC e TV em **VLANs** ou sub-redes diferentes (ex.: TV numa rede “IoT” separada), a não ser que o roteador repasse multicast (mDNS/SSDP) e permita a porta 8060 entre elas;
   - uma **VPN** ativa no PC, que pode desviar o tráfego da rede local.
3. **Firewall do Windows.** Na primeira busca, o Windows pergunta se o RokuDeck pode usar a rede: é preciso permitir em **Redes privadas**. Se você recusou, abra **Segurança do Windows › Firewall e proteção de rede › Permitir um app pelo firewall** e marque o RokuDeck em **Privada**.
4. **Perfil da rede.** Se a sua rede está como **Pública** no Windows, a permissão para redes privadas não vale. Em **Configurações do Windows › Rede e Internet › (sua conexão) › Tipo de perfil de rede**, escolha **Privada** (só em redes de confiança, como a de casa).
5. **SSDP bloqueado.** Alguns roteadores, *mesh* e repetidores filtram multicast. A varredura da porta 8060 ainda acha a TV se o PC e a TV estiverem no mesmo `/24` (ex.: `192.168.0.x`). Em redes maiores (ex.: `/16`), só o SSDP funciona.
6. **Procure de novo.** Clique em **Procurar novamente** (botão de atualizar na lista de dispositivos). A busca leva alguns segundos.

Ainda não apareceu? Confira se o celular, na mesma rede, encontra a TV pelo app oficial da Roku. Se nem ele encontra, o problema está na rede (ou na TV), não no PC.

## A TV aparece com “Acesso limitado” ou recusa comandos

Em firmwares mais novos, a Roku bloqueia o controle pela rede por padrão. Quando isso acontece, o ponto da TV fica amarelo (**Acesso limitado**), a aba **Agora** avisa que a TV está bloqueando consultas e os comandos podem falhar com “A TV recusou o comando (controle por apps limitado)”.

Para liberar, na própria TV, com o controle físico:

**Configurações › Sistema › Configurações avançadas › Controle por apps móveis › Permissivo**

- **Permissivo**: o RokuDeck vê o que está passando e envia comandos. É o modo recomendado.
- **Limitado**: a TV bloqueia as consultas de status e alguns comandos.
- **Desativado**: a TV não aceita nenhum comando pela rede.

Depois de mudar, clique em **Procurar novamente**. A opção vale para qualquer app que controla a TV pela rede local, inclusive o app oficial da Roku.

## O botão “Ligar” não liga a TV

Uma TV desligada não responde à rede; o RokuDeck tenta acordá-la por **Wake-on-LAN** (um pacote especial enviado na rede local) e depois manda o comando de ligar. Para funcionar:

- **Inicialização rápida da TV** ativada na Roku: **Configurações › Sistema › Energia › Inicialização rápida da TV** (em alguns modelos, “modo de espera em rede”). Sem ela, a placa de rede da TV desliga junto com a TV. A opção gasta um pouco mais de energia em espera.
- A TV precisa ter sido **vista ligada pelo RokuDeck ao menos uma vez**, para ele guardar o endereço MAC dela.
- O PC e a TV precisam estar no **mesmo segmento de rede** (o pacote não atravessa roteadores nem VLANs).
- **Por Wi-Fi**, alguns modelos não acordam. Se possível, use cabo de rede na TV.

Aparelhos Roku que não são TV (Express, Stick, Ultra) normalmente ficam sempre em espera e não precisam ser “ligados”; desligar a TV conectada a eles não é possível pelo RokuDeck.

## O Windows mostra “O Windows protegeu o computador”

É o SmartScreen. O instalador do RokuDeck ainda não tem assinatura digital (Authenticode), e o SmartScreen avisa sobre programas sem assinatura ou com poucos downloads. Para instalar, clique em **Mais informações › Executar assim mesmo**.

O código é aberto e o instalador é gerado pelo GitHub Actions a partir dele. A assinatura está sendo preparada: veja [assinatura.md](assinatura.md). Se preferir, compile você mesmo (veja [Desenvolvimento](../README.md#desenvolvimento)).

## O antivírus bloqueia ou apaga o RokuDeck

Programas sem assinatura digital às vezes são marcados por engano (falso positivo), e a varredura da porta 8060 na rede local pode ser vista como “varredura de portas” por algumas suítes de segurança (o Kaspersky, por exemplo).

- Baixe o instalador **só** da página de [Releases](https://github.com/Nukeer/rokudeck/releases) oficial.
- Adicione o RokuDeck às exceções do antivírus (o executável fica na pasta escolhida na instalação; por padrão, dentro de `%LOCALAPPDATA%`) e, se houver, libere-o na proteção de rede/firewall do antivírus.
- Se o antivírus tem um firewall próprio, ele pode bloquear a descoberta mesmo com o Firewall do Windows liberado: permita o RokuDeck em redes locais/confiáveis.
- Informe o falso positivo ao fabricante do antivírus; isso ajuda todos os usuários.

Para quem compila: o erro `Acesso negado (os error 5)` ao compilar em release é o antivírus apagando os *build scripts* do Rust; o projeto já contorna isso (veja [Desenvolvimento](../README.md#desenvolvimento)).

## Os atalhos de teclado não funcionam

**Na janela do RokuDeck** (setas, `Enter`, `Espaço`, `H`, `M`…):

- Uma TV precisa estar selecionada e respondendo.
- As teclas não vão para a TV quando o cursor está num campo de texto, quando as Configurações ou outro painel estão abertos, ou quando um botão focado pelo teclado usa a tecla (ex.: `Enter` num botão). Clique numa área vazia da janela e tente de novo.
- Com o **Modo digitação** ligado, as teclas viram texto na TV; `Esc` sai do modo.

**Atalhos globais** (com a janela minimizada):

- Vêm **desligados**: ative em **Configurações › Atalhos globais**.
- Cada atalho registrado mostra **Ativo**. Se aparecer um erro, a combinação já está em uso por outro programa: clique em **Gravar** e escolha outra (com Ctrl, Alt ou Win).
- Os comandos vão para a TV selecionada no RokuDeck, e o app precisa estar aberto (pode ficar na bandeja).

## Tenho várias TVs. Como o RokuDeck lida com isso?

- Todas as Rokus encontradas aparecem na lista; a selecionada recebe os comandos do controle, do teclado, dos atalhos globais e das macros.
- Dê **apelidos** (ex.: “Sala”, “Quarto”) e reordene a lista para não confundir; oculte as que não são suas (ex.: do vizinho numa rede compartilhada). Veja [A janela principal](guia.md#a-janela-principal).
- Agendamentos e controle parental podem valer para uma TV ou para **Todas as TVs** (no controle parental, cada TV tem o seu próprio limite).
- Roda uma macro por TV de cada vez, mas TVs diferentes podem rodar macros ao mesmo tempo.

## As notificações não aparecem

- Ative em **Configurações › Notificações do Windows** e ligue os tipos desejados; use **Enviar notificação de teste**.
- Confira se o Windows não está bloqueando: **Configurações do Windows › Sistema › Notificações** (o RokuDeck precisa estar permitido) e o modo **Não incomodar** / Assistente de foco.
- As notificações só são enviadas com o RokuDeck aberto (pode ficar na bandeja).

## Como funcionam as atualizações?

Ao abrir, o RokuDeck consulta o último release **publicado** no GitHub e, se houver versão nova, mostra um aviso com **Atualizar** / **Depois**. Também dá para conferir em **Configurações › Atualizações › Verificar agora** e instalar com **Baixar e instalar**. A assinatura do pacote é verificada antes de instalar e o app reinicia sozinho; suas configurações são mantidas.

Se a verificação falhar, confira o acesso à internet e se um proxy ou firewall não bloqueia o `github.com`. Você também pode baixar o instalador novo na página de [Releases](https://github.com/Nukeer/rokudeck/releases) e instalar por cima: os dados não se perdem. Para não verificar ao abrir, desligue **Verificar atualizações ao abrir**.

## Onde ficam os meus dados? Como recomeçar do zero?

Tudo fica no seu PC:

| Pasta | O que tem |
| --- | --- |
| `%APPDATA%\com.rokudeck.app` | `settings.json` (configurações, regras, macros, token da API), `known_devices.json` (TVs conhecidas, apelidos, MACs), `usage_history.json` (histórico de uso), `parental_usage.json` (uso do dia no controle parental), `sleep_timers.json` (timers ativos) |
| `%LOCALAPPDATA%\com.rokudeck.app\logs` | `rokudeck.log` e os logs anteriores (até ~2 MB cada, os 5 mais recentes) |
| `%LOCALAPPDATA%\com.rokudeck.app` | dados do WebView, incluindo favoritos e a última TV usada |

Para recomeçar do zero: encerre o RokuDeck (**Sair** no menu da bandeja), apague as pastas `%APPDATA%\com.rokudeck.app` e `%LOCALAPPDATA%\com.rokudeck.app` (cole o caminho na barra do Explorer) e abra o app de novo; o assistente de configuração volta a aparecer. Para apagar só uma parte, use **Apagar histórico** (Histórico de uso), **Esquecer** (Dispositivos) ou **Rever assistente**. Ao desinstalar, o desinstalador oferece apagar também os dados do app; sem marcar essa opção, as pastas ficam.

## Como exportar os logs para relatar um problema?

1. Se o problema for intermitente, ligue **Configurações › Diagnóstico › Logs detalhados** e reproduza o problema.
2. Clique em **Exportar logs**. É gerado um `RokuDeck-logs-AAAAMMDD-HHMM.zip` na pasta Downloads, com os logs, as configurações (`settings.json`) e os dispositivos conhecidos (endereços MAC mascarados).
3. Anexe o `.zip` a uma [issue](https://github.com/Nukeer/rokudeck/issues) e desligue os **Logs detalhados**.

> **Atenção:** se você usa a API local ou o MQTT, o `settings.json` dentro do `.zip` contém o token da API e a senha do broker. Antes de anexar a uma issue pública, abra o `.zip` e apague esses valores (campos `token` e `password`), ou gere um novo token depois (**Gerar novo token**) e troque a senha do broker. O arquivo de log em si nunca registra esses segredos.

**Abrir pasta de logs** mostra os arquivos no Explorer, se você preferir olhar antes.

## Fechei a janela e o RokuDeck continua rodando

É de propósito: fechar a janela só esconde o RokuDeck na bandeja, perto do relógio, para que agendamentos, timers, controle parental, notificações e atalhos globais continuem funcionando. Clique no ícone para abrir a janela de novo, ou use **Sair** no menu do ícone para encerrar.

## O RokuDeck envia meus dados para algum lugar?

Não. Não há conta, anúncios nem telemetria. O app conversa com as TVs na rede local, consulta o GitHub para atualizações (dá para desligar) e, só se você ativar, conecta ao broker MQTT que você configurar ou abre a API local. Detalhes em [Privacidade](../README.md#privacidade).
