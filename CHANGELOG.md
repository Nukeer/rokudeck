# Changelog

Todas as mudanças relevantes do RokuDeck, agrupadas por versão. Este arquivo é gerado automaticamente a partir dos commits com o [git-cliff](https://git-cliff.org) (`npm run changelog`); não edite à mão.

## [0.6.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.6.0) - 15/12/2026

### Novidades

- API local e MQTT com Home Assistant discovery ([#14](https://github.com/Nukeer/rokudeck/issues/14))
- Seção de integrações nas configurações ([#14](https://github.com/Nukeer/rokudeck/issues/14))

### Documentação

- Documenta a API local e o MQTT ([#14](https://github.com/Nukeer/rokudeck/issues/14))
- CHANGELOG.md gerado pelo git-cliff e instruções no README ([#20](https://github.com/Nukeer/rokudeck/issues/20))

### Outros

- **changelog:** Configura o git-cliff e o script npm run changelog ([#20](https://github.com/Nukeer/rokudeck/issues/20))
- **release:** Notas do release geradas pelo git-cliff ([#20](https://github.com/Nukeer/rokudeck/issues/20))

## [0.5.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.5.0) - 15/12/2026

### Novidades

- **ecp2:** Cliente ECP-2 com eventos em tempo real no backend ([#13](https://github.com/Nukeer/rokudeck/issues/13))
- **realtime:** Aplicar eventos ECP-2 no frontend com fallback para polling ([#13](https://github.com/Nukeer/rokudeck/issues/13))

### Documentação

- **ecp2:** Documentar o protocolo ECP-2 e as fontes ([#13](https://github.com/Nukeer/rokudeck/issues/13))

## [0.4.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.4.0) - 15/12/2026

### Novidades

- **historico:** Registra o tempo de uso por dia, TV e app ([#11](https://github.com/Nukeer/rokudeck/issues/11))
- **historico:** Aba Uso com gráficos e seção nas configurações ([#11](https://github.com/Nukeer/rokudeck/issues/11))
- **dispositivos:** Apelidos, ordem e ocultos no backend ([#12](https://github.com/Nukeer/rokudeck/issues/12))
- **dispositivos:** Renomear, reordenar e ocultar TVs na interface ([#12](https://github.com/Nukeer/rokudeck/issues/12))

### Documentação

- **historico:** Documenta o histórico de uso e a privacidade ([#11](https://github.com/Nukeer/rokudeck/issues/11))
- **dispositivos:** README e CI dos apelidos de TV ([#12](https://github.com/Nukeer/rokudeck/issues/12))

## [0.3.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.3.0) - 15/12/2026

### Novidades

- **macros:** Backend de macros de teclas ([#9](https://github.com/Nukeer/rokudeck/issues/9))
- **macros:** Interface de macros com gravação e editor ([#9](https://github.com/Nukeer/rokudeck/issues/9))
- **agendamentos:** Agendador e execução de ações no backend ([#8](https://github.com/Nukeer/rokudeck/issues/8))
- **agendamentos:** Seção de agendamentos nas Configurações ([#8](https://github.com/Nukeer/rokudeck/issues/8))
- **notificacoes:** Notificações do Windows no backend ([#10](https://github.com/Nukeer/rokudeck/issues/10))
- **notificacoes:** Seção de notificações nas configurações ([#10](https://github.com/Nukeer/rokudeck/issues/10))
- Integra agendamentos, macros, atalhos e notificações ([#31](https://github.com/Nukeer/rokudeck/issues/31))

### Documentação

- **macros:** Descreve as macros de teclas nos READMEs ([#9](https://github.com/Nukeer/rokudeck/issues/9))
- **agendamentos:** Descreve os agendamentos no README ([#8](https://github.com/Nukeer/rokudeck/issues/8))
- **notificacoes:** Documenta as notificações do Windows ([#10](https://github.com/Nukeer/rokudeck/issues/10))

## [0.2.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.2.0) - 14/12/2026

### Novidades

- **sleep-timer:** Mantém os timers de desligar após reiniciar o app ([#6](https://github.com/Nukeer/rokudeck/issues/6))
- **settings:** Configuração onboarding do assistente de primeira execução ([#7](https://github.com/Nukeer/rokudeck/issues/7))
- **ui:** Assistente de primeira execução ([#7](https://github.com/Nukeer/rokudeck/issues/7))
- **diagnostics:** Log em arquivo com rotação, panics e exportação dos logs ([#4](https://github.com/Nukeer/rokudeck/issues/4))
- **ui:** Seção Diagnóstico e envio de erros da interface ao log ([#4](https://github.com/Nukeer/rokudeck/issues/4))

### Correções

- **parental:** Grava o uso pendente ao fechar o app ([#5](https://github.com/Nukeer/rokudeck/issues/5))

### Documentação

- Logs e diagnóstico no README ([#4](https://github.com/Nukeer/rokudeck/issues/4))

## [0.1.0](https://github.com/Nukeer/rokudeck/releases/tag/v0.1.0) - 13/12/2026

### Novidades

- Interface com lista de TVs, preview do que está tocando e controle remoto
- Backend Rust com descoberta das TVs, API ECP e bandeja
- Backend de busca global, deep link, segurar tecla, canais da TV e Wake-on-LAN
- Abas, busca global, links do YouTube, favoritos, canais da TV e ligar TV desligada
- Ícone próprio do app (TV com ondas de sinal)
- **backend:** Store de configurações e mensagens em pt-BR/en
- **ui:** Interface em português e inglês e tela de Configurações
- **backend:** Atalhos globais e iniciar com o Windows
- **ui:** Seção de atalhos globais e iniciar com o Windows
- **backend:** Timer de desligar e controle parental por tempo diário
- **ui:** Timer de desligar e controle parental
- **backend:** Atualização automática via GitHub Releases
- **ui:** Seção de Atualizações e aviso de nova versão

### Correções

- **ui:** Status da verificação manual e aviso no rodapé

### Documentação

- README com funcionalidades, prints, limitações e licença MIT
- README em inglês e configuração de idioma
- Atualização automática, chave de assinatura e como publicar release

### Outros

- Esqueleto do app Tauri + Svelte + Tailwind
- Contorna falso positivo do antivírus no build de release e reduz o executável
- Renomeia o app para RokuDeck
- Formata o código Rust com rustfmt (indentação de 2 espaços)
- Verificação em push/PR, release com instalador e Dependabot
- Metadados do pacote (autor, licença e repositório)
- Dependabot ignora TypeScript 7.0.x, incompatível com svelte-check
- Release assina os artefatos do atualizador e publica o latest.json
- Script npm run version:bump para atualizar a versão
- Ignora a pasta de worktrees dos agentes


