# Guia de uso do RokuDeck

🇧🇷 Português | [🇺🇸 English](guide.md)

Este guia percorre o RokuDeck tela por tela, com os nomes que aparecem no app. Se algo não funcionar, veja as [perguntas frequentes](faq.md).

- [Primeira execução: assistente de configuração](#primeira-execução-assistente-de-configuração)
- [A janela principal](#a-janela-principal)
- [Agora](#agora) · [Apps](#apps) · [Buscar & Links](#buscar--links) · [Canais](#canais) · [Macros](#macros) · [Uso](#uso)
- [TV desligada e Wake-on-LAN](#tv-desligada-e-wake-on-lan)
- [Configurações](#configurações)
- [Bandeja, inicialização e atualizações](#bandeja-inicialização-e-atualizações)
- [Acessibilidade](#acessibilidade)
- [Limitações](#limitações)

## Primeira execução: assistente de configuração

Na primeira abertura, o **Assistente de configuração** leva cinco passos. Dá para **Pular** a qualquer momento e revê-lo depois em **Configurações › Assistente de configuração › Rever assistente**.

1. **Bem-vindo ao RokuDeck**: escolha o idioma.
2. **Mesma rede**: o PC e a TV precisam estar no mesmo roteador. Na primeira busca, o **Firewall do Windows** pergunta se o RokuDeck pode usar a rede: marque **Redes privadas** e clique em **Permitir**.
3. **Configure a TV**: na Roku, abra **Configurações › Sistema › Configurações avançadas › Controle por apps móveis** e escolha **Permissivo**.
4. **Procurar TVs**: lista as Rokus encontradas e diz se cada uma está **Pronta** ou com acesso limitado. **Procurar novamente** refaz a busca.
5. **Tudo pronto!**: dicas sobre atalhos, bandeja e configurações.

| Mesma rede e firewall | Configure a TV | Procurar TVs |
| --- | --- | --- |
| ![Passo 2 do assistente](img/onboarding-network.png) | ![Passo 3 do assistente](img/onboarding-tv.png) | ![Passo 4 do assistente](img/onboarding-find.png) |

## A janela principal

A janela tem três colunas: a **lista de dispositivos** à esquerda, as **abas** no centro e o **controle remoto** à direita.

Na lista de dispositivos:

- Cada Roku que respondeu mostra o app aberto e o progresso. O ponto colorido indica o estado: verde (**Respondendo**), amarelo (**Acesso limitado**, veja a [FAQ](faq.md#a-tv-aparece-com-acesso-limitado-ou-recusa-comandos)) ou vermelho (**Sem resposta**).
- O botão de atualizar (**Procurar novamente**) refaz a busca na rede; a engrenagem abre as **Configurações**.
- **Desligadas / fora da rede** lista as TVs que já foram vistas, mas não responderam agora (veja [TV desligada e Wake-on-LAN](#tv-desligada-e-wake-on-lan)).
- Passe o mouse sobre um dispositivo para **Renomear** (lápis; `Enter` salva, `Esc` cancela, **Restaurar nome original** volta ao nome da TV), arrastar pela alça para reordenar (ou `Alt+↑/↓` com o dispositivo em foco) e **Ocultar** (ex.: a TV do vizinho numa rede compartilhada). **Mostrar ocultas (N)**, no fim da lista, traz as ocultas de volta.

O RokuDeck lembra a última TV usada e a seleciona na próxima abertura. A selecionada é atualizada a cada segundo; as demais, a cada 5 segundos.

## Agora

![Aba Agora com a TV ao vivo e o controle remoto](img/now-dark.png)

A aba **Agora** mostra o que a TV selecionada está fazendo: app em uso, estado (**Reproduzindo**, **Pausado**, **Carregando**), barra de progresso, tempo decorrido e restante. Na **TV ao vivo** (antena), aparecem o canal, o programa, a descrição, a classificação indicativa e a qualidade do **Sinal**.

**Controle remoto.** Direcionais, OK, **Voltar**, **Início**, **Replay instantâneo**, **Opções (\*)**, mídia, volume, **Buscar** e **Achar controle** (faz o controle físico apitar, nos modelos que têm). O botão de energia alterna ligar/desligar; a setinha ao lado (**Mais opções de energia**) tem **Ligar** e **Desligar** separados. Nas Roku TVs há também **Canal +/-** e as entradas (**Antena**, **HDMI 1** a **4**, **AV**). Setas, retroceder/avançar e volume repetem enquanto o botão ou a tecla estiver pressionado.

**Enviar texto.** Digite no campo e clique em **Enviar** para mandar o texto à busca da TV. Com o **Modo digitação** ligado, cada tecla vai direto para a TV (`Esc` sai do modo).

**Timer de desligar.** O botão de relógio, ao lado do estado de energia, abre o **Timer de desligar**: escolha 15, 30, 45, 60 ou 90 min, **Outro tempo (minutos)** ou **Ao fim do vídeo**. Com o timer ativo, aparecem o tempo restante, **Cancelar** e **+15 min**. A ação (desligar ou voltar ao início) e o aviso prévio ficam em [Configurações › Timer de desligar](#timer-de-desligar). Os timers sobrevivem a fechar e reabrir o app, mas um timer que vence com o app fechado não é disparado depois.

### Atalhos de teclado

Com a janela em foco, o teclado vira controle remoto. O botão **Atalhos**, acima das abas, mostra a lista.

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
| `I` | Opções (\*) |

As teclas não vão para a TV quando o cursor está num campo de texto, quando um painel está aberto ou quando um controle focado pelo teclado usa a tecla (ex.: `Enter` num botão, setas nas abas). Para controlar a TV com o RokuDeck minimizado, use os [Atalhos globais](#atalhos-globais).

## Apps

![Aba Apps com a grade de apps instalados](img/apps.png)

**Apps instalados** mostra a grade com os ícones dos apps da TV. Um clique abre o app.

## Buscar & Links

![Aba Buscar & Links](img/search-links.png)

- **Buscar na TV**: abre a busca da Roku já preenchida, em **Todos os apps** ou num app escolhido em **Abrir em**. Com **Abrir direto no app**, pula a tela de resultados.
- **Abrir link**: cole um link do YouTube (`watch`, `youtu.be`, Shorts, lives ou embed) e clique em **Abrir** para tocar o vídeo na TV. **Salvar nos favoritos** guarda o link.
- **Favoritos**: links salvos e conteúdos de qualquer app. Em **Adicionar**, informe nome, app, **Tipo de mídia** e **ID do conteúdo (contentId)**.

## Canais

![Aba Canais com a lista de canais da antena](img/channels.png)

Só nas Roku TVs. **Canais da TV** lista os canais da antena, com filtro por número ou nome e a indicação **No ar** no canal sintonizado. Um clique sintoniza. **Mostrar ocultos** inclui os canais escondidos na TV e **Atualizar lista** relê a lista. Se não houver canais, faça a busca de canais na TV (**Configurações › Entradas da TV › Antena**).

## TV desligada e Wake-on-LAN

![TV desligada com o botão Ligar](img/offline.png)

TVs que o RokuDeck já viu, mas que não responderam agora, ficam em **Desligadas / fora da rede**. O botão **Ligar** envia o sinal de Wake-on-LAN e tenta ligar a TV. Para funcionar:

- a TV precisa ter sido vista ligada pelo app ao menos uma vez (para guardar o endereço MAC);
- a **Inicialização rápida da TV** (ou o modo de espera em rede) deve estar ativada em **Configurações › Sistema › Energia** na Roku;
- o PC e a TV precisam estar no mesmo segmento de rede; por Wi-Fi, alguns modelos não acordam.

## Macros

![Aba Macros com três macros salvas](img/macros.png)

A aba aparece depois de ativar **Configurações › Macros de teclas**. Uma macro é uma sequência de passos (**Tecla**, **Texto**, **Abrir app**, **Canal**, **Esperar** e **Buscar**) executada com um clique na TV selecionada.

- **Nova macro** abre o editor: dê um nome, ajuste o **Intervalo entre passos (ms)** e adicione os passos (até 50).
- **Gravar** usa o próprio RokuDeck: use o controle, os apps, os canais e o texto normalmente; cada comando vai para a TV e vira um passo, e pausas longas viram passos **Esperar**. **Parar e editar** abre o editor com o resultado.
- **Executar** (▶) roda a macro na TV selecionada; durante a execução aparecem o progresso e **Cancelar**. Roda uma macro por TV de cada vez, e o RokuDeck precisa ficar aberto até o fim.

Uma macro também pode ser **agendada** (ação **Executar macro** em [Agendamentos](#agendamentos)) e ganhar um **atalho global** (lista **Macros** em [Atalhos globais](#atalhos-globais)).

## Uso

![Aba Uso com o gráfico por dia e o ranking de apps](img/usage.png)

A aba aparece depois de ativar **Configurações › Histórico de uso**. Escolha o período (**Últimos 7 dias**, **Últimos 30 dias** ou um mês) e a TV (ou **Todas as TVs**) para ver:

- **Tempo total**, **Média por dia**, **App mais usado** e quanto do tempo estava **Reproduzindo**;
- **Uso por dia**: barras empilhadas por app, com dica ao passar o mouse ou focar; **Ver como tabela** mostra os mesmos dados em tabela;
- **Apps mais usados**: o ranking do período.

O tempo conta só com um app aberto (a tela inicial, o protetor de tela e a TV com a tela apagada não contam) e só enquanto o RokuDeck está aberto (pode ficar na bandeja).

## Configurações

![Configurações: Idioma, Aparência e Dispositivos](img/settings.png)

A engrenagem na lista de dispositivos abre as **Configurações**. Cada seção é um cartão; as que têm interruptor no canto ligam e desligam o recurso (quase todos vêm desligados, exceto o timer de desligar). `Esc` fecha o painel.

### Idioma

Português ou inglês, para a interface, as mensagens e o menu da bandeja. Em **Automático**, o app segue o idioma do Windows. A troca vale na hora.

### Aparência

Tema **Sistema** (acompanha o Windows na hora, inclusive a barra de título), **Escuro** ou **Claro**.

![Aba Agora no tema claro](img/now-light.png)

### Dispositivos

Apelido, ordem e **Oculta** de cada dispositivo conhecido. Ocultar só tira o dispositivo da lista e dos seletores: agendamentos, notificações e controle parental continuam valendo para ele. **Esquecer** (lixeira) apaga o dispositivo da lista de conhecidos, com apelido e ordem; se ainda estiver na rede, ele volta na próxima busca.

### Notificações do Windows

Avisos do Windows mesmo com o RokuDeck na bandeja. Em **Avisar quando**, cada tipo tem o seu interruptor:

- **A TV ligar ou desligar** (conferido a cada 30 segundos; “desligou” só após duas leituras seguidas);
- **Começar outro programa na TV ao vivo** (a cada minuto);
- **Timer de desligar** e **Limite do controle parental**;
- **Um agendamento falhar** (com a opção **Também quando der certo**);
- **Uma macro iniciada por atalho global terminar**.

**Enviar notificação de teste** confere se os avisos aparecem. Clicar numa notificação traz o RokuDeck para a frente.

### Timer de desligar

Define a **Ação** do timer (**Desligar** ou **Voltar ao início**) e o **Avisar antes** (sem aviso, 30 segundos, 1, 2 ou 5 minutos). Em aparelhos Roku que não são TV (Express, Stick…), “Desligar” pode só colocar o aparelho em espera. O timer em si é iniciado na aba [Agora](#agora).

### Controle parental

![Configurações: Controle parental](img/settings-parental.png)

Limite diário de tempo por app. Em **Adicionar regra**, escolha a TV (ou **Todas as TVs**, em que cada TV tem o seu próprio limite), o app e os **Minutos por dia**. Quando o limite acaba, o RokuDeck tira o app da tela (**Ao atingir o limite**: **Voltar ao início** ou **Desligar a TV**). **O dia começa às** define a hora em que o uso zera; **Uso hoje** mostra o consumo e tem **Zerar uso de hoje**.

O controle parental só funciona com o RokuDeck aberto (pode ficar na bandeja) e o PC ligado: ative **Iniciar com o Windows**.

### Tempo real (ECP-2)

Experimental. O RokuDeck abre uma conexão WebSocket com cada dispositivo e recebe na hora as mudanças de app, de reprodução e de energia. Enquanto conectado, a TV selecionada é consultada só a cada 5 segundos; sem conexão, o app volta sozinho ao modo normal. **Conexões** mostra o estado de cada dispositivo, e um selo “tempo real” aparece na lista. Só leitura: nenhum comando passa por essa conexão. Detalhes em [ecp2.md](ecp2.md).

### Histórico de uso

**Registrar o uso das TVs** liga a aba [Uso](#uso). **Guardar por** define o prazo (30, 90, 180 dias ou 1 ano). **Exportar CSV** salva todo o histórico na pasta Downloads; **Apagar histórico** apaga tudo. Os dados ficam só neste PC.

### Agendamentos

![Configurações: Agendamentos](img/settings-schedules.png)

Liga, desliga, vai para o início, abre um app, sintoniza um canal ou executa uma macro em horários fixos. Em **Adicionar agendamento**, escolha a TV (ou **Todas as TVs**), o **Horário**, os **Dias** (atalhos **Todos os dias**, **Dias úteis**, **Fim de semana**) e a **Ação**. Cada agendamento tem **Testar agora**; embaixo ficam **Próximas execuções** e o **Histórico**.

- Só roda com o RokuDeck aberto e o PC ligado. Horários perdidos com o PC desligado ou em espera não são executados depois (há só cerca de 2 minutos de tolerância ao voltar da suspensão).
- Para ligar a TV e abrir um app, crie dois agendamentos com um minuto de diferença, ou agende uma macro com a sequência inteira.

### Atalhos globais

Desligados por padrão: ative o interruptor da seção. Controle a TV pelo teclado em qualquer programa, com o RokuDeck minimizado ou na bandeja. Os comandos vão para a TV selecionada no RokuDeck, e cada atalho registrado mostra **Ativo**. Para trocar uma combinação, clique em **Gravar** e pressione as teclas (precisa de Ctrl, Alt ou Win); **Restaurar padrões** volta ao original.

| Ação | Atalho padrão |
| --- | --- |
| Reproduzir/pausar | `Ctrl+Alt+Espaço` |
| Aumentar / diminuir volume | `Ctrl+Alt+PageUp` / `Ctrl+Alt+PageDown` |
| Mudo | `Ctrl+Alt+End` |
| Retroceder / Replay instantâneo / Avançar | `Ctrl+Alt+F7` / `F8` / `F9` |
| Início | `Ctrl+Alt+Home` |
| Voltar | `Ctrl+Alt+Backspace` |
| Ligar/desligar | sem atalho |
| Mostrar o RokuDeck | `Ctrl+Alt+F10` |

Com as macros ativadas, a lista **Macros** permite dar um atalho a cada macro.

### Iniciar com o Windows

Abre o RokuDeck ao entrar no Windows; com **Iniciar minimizado na bandeja**, sem mostrar a janela. Recomendado para quem usa controle parental, timers, agendamentos, macros ou atalhos globais, que só funcionam com o app em execução.

### Macros de teclas

Liga a aba [Macros](#macros) e mostra quantas macros estão salvas.

### API local (HTTP) e MQTT / Home Assistant

![Configurações: API local e MQTT](img/settings-integrations.png)

- **API local (HTTP)**: API HTTP/JSON em `127.0.0.1:8765` para scripts e automação. Toda rota exige o **Token de acesso (Authorization: Bearer)**, que você pode **Mostrar**, **Copiar** ou trocar com **Gerar novo token**. **Aceitar conexões da rede local** abre a API para outros aparelhos (HTTP sem criptografia: só em redes de confiança).
- **MQTT / Home Assistant**: com **Conectar ao broker**, o estado de cada TV é publicado no broker e os comandos chegam por tópicos. Com **Home Assistant discovery**, as TVs aparecem no Home Assistant com o app atual, se estão ligadas, um interruptor e botões do controle. **Testar conexão** confere o broker.

Rotas, tópicos e exemplos em [api.md](api.md).

### Atualizações

**Verificar atualizações ao abrir** (ligado por padrão), a **Versão atual**, **Verificar agora** e, quando houver versão nova, **Baixar e instalar** com barra de progresso. O app confere a assinatura do pacote e reinicia sozinho.

### Diagnóstico

**Logs detalhados** grava mais detalhes (use só enquanto investiga um problema). **Abrir pasta de logs** mostra a pasta no Explorer. **Exportar logs** gera um `.zip` na pasta Downloads com os logs, as configurações e os dispositivos conhecidos, para anexar a uma issue. Os endereços MAC e os segredos (token da API local, usuário e senha do MQTT) saem mascarados; mesmo assim, dê uma olhada rápida antes de anexar a uma issue pública ([detalhes](faq.md#como-exportar-os-logs-para-relatar-um-problema)).

### Assistente de configuração

**Rever assistente** abre de novo o [guia da primeira execução](#primeira-execução-assistente-de-configuração).

## Bandeja, inicialização e atualizações

- Fechar a janela só esconde o RokuDeck na **bandeja**, perto do relógio. A dica do ícone mostra o que está tocando (ex.: `Sala — Netflix ▶ 42:10 / faltam 1:17:50`). Para encerrar, use **Sair** no menu do ícone.
- Ao abrir, o app procura uma versão nova no GitHub e mostra um aviso discreto com **Atualizar** / **Depois**.

## Acessibilidade

- Navegação completa pelo teclado: `Tab`, setas nas abas e nos controles segmentados, `Esc` fecha painéis e devolve o foco a quem os abriu.
- Foco sempre visível, nomes acessíveis nos botões só com ícone e avisos lidos por leitores de tela.
- Contraste WCAG AA nos dois temas e animações reduzidas quando o Windows pede menos movimento.

## Limitações

O RokuDeck usa o External Control Protocol (ECP) da Roku, que tem limites:

- **Sem imagem da tela**: não há captura nem espelhamento. A prévia é só informação (app, estado, tempo).
- **Título do conteúdo**: o ECP quase nunca informa o nome do filme ou episódio; só na TV ao vivo (nome do programa) ou quando o app o expõe.
- **Duração**: alguns apps (ex.: Netflix) não a informam, então não há tempo restante nem barra completa.
- **Volume**: dá para aumentar, diminuir e silenciar, mas não para ler o nível atual.
- **Controle por apps móveis**: em firmwares novos, a Roku bloqueia consultas e comandos por padrão; escolha **Permissivo** (veja a [FAQ](faq.md#a-tv-aparece-com-acesso-limitado-ou-recusa-comandos)).
