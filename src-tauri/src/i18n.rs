//! Textos do backend em português (Brasil) e inglês.
//!
//! Cada mensagem é uma variante de [`Msg`] e tem os dois idiomas lado a lado
//! num único braço de [`Msg::tr`]. Para adicionar uma mensagem: uma variante no
//! enum e um braço no `match`, na seção da sua funcionalidade (as seções são
//! separadas por linhas em branco para os merges entre branches não colidirem).
//!
//! Os comandos convertem erros com [`TrResult::tr_err`], usando o idioma
//! efetivo lido de `SettingsState` (ver `settings.rs`).

/// Idioma efetivo da interface (já resolvido: nunca "auto").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
  #[default]
  PtBr,
  En,
}

impl Lang {
  /// Código BCP 47 usado no frontend e em `settings.json`.
  pub fn code(self) -> &'static str {
    match self {
      Lang::PtBr => "pt-BR",
      Lang::En => "en",
    }
  }

  /// Converte um código de idioma ("pt-BR", "pt_PT", "en-US"...) num idioma
  /// suportado: qualquer variante de português vira `PtBr`; o resto, `En`.
  pub fn from_code(code: &str) -> Lang {
    let code = code.trim().to_ascii_lowercase();
    if code == "pt" || code.starts_with("pt-") || code.starts_with("pt_") {
      Lang::PtBr
    } else {
      Lang::En
    }
  }
}

/// Mensagens exibidas ao usuário (erros dos comandos, bandeja...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
  // --- TV / ECP (ecp.rs) ---
  TvUnreachable,
  TvForbidden,
  TvHttpStatus(u16),
  TvInvalidResponse(String),
  TvEmptyIcon,
  InvalidIp(String),
  UnknownKey(String),
  InvalidAppId(String),
  InvalidChannel(String),
  InvalidMediaType(String),
  InvalidContentId,
  InvalidKeyword,

  // --- Comandos (commands.rs) ---
  TextTooLong,
  IconCacheUnavailable,
  UnknownDevice(String),
  NoKnownMac(String),
  WolSendFailed,
  TrayIconNotFound,
  TrayTooltipFailed(String),

  // --- Armazenamento (storage.rs, known.rs, settings.rs) ---
  AppDataDirUnavailable(String),
  DataDirCreateFailed(String),
  KnownSaveFailed(String),
  KnownListUnavailable,
  SettingsUnavailable,
  SettingsSaveFailed(String),
  SettingsInvalid(String),

  // --- Bandeja (tray.rs) ---
  TrayShow,
  TrayQuit,

  // --- [devices] apelidos/ordem/ocultos: variantes aqui ---
  /// (máximo de caracteres)
  DeviceAliasInvalid(usize),
  DevicesInvalidSerial,
  DevicesTooMany(usize),

  // --- [parental] limites de tempo: variantes aqui ---
  ParentalTooManyRules(usize),
  ParentalInvalidMinutes,
  ParentalInvalidResetHour,
  ParentalInvalidRule,
  ParentalSaveFailed(String),
  ParentalUnavailable,

  // --- [shortcuts] atalhos globais + iniciar com o Windows: variantes aqui ---
  /// Atalho não reconhecido.
  ShortcutInvalid(String),
  /// Atalho sem Ctrl/Alt/Win.
  ShortcutNeedsModifier(String),
  /// (atalho, ação que já o usa, ação nova).
  ShortcutDuplicate(String, String, String),
  ShortcutInUse,
  ShortcutTargetInvalid,
  AutostartFailed(String),
  // --- [sleepTimer] timer de desligamento: variantes aqui ---
  SleepTimerDisabled,
  SleepTimerInvalidMinutes,
  SleepTimerInvalidWarning,
  SleepTimerUnavailable,
  // --- [updater] atualização automática: variantes aqui ---
  UpdateNoInternet,
  UpdateSignatureInvalid,
  UpdateNotAvailable,
  UpdateAlreadyInstalling,
  UpdateFailed(String),

  // --- [diagnostics] logs e exportação: variantes aqui ---
  DiagnosticsLogDirUnavailable(String),
  DiagnosticsDownloadDirUnavailable,
  DiagnosticsOpenFailed(String),
  DiagnosticsExportFailed(String),

  // --- [history] histórico de uso: variantes aqui ---
  /// (mínimo, máximo) de dias.
  HistoryInvalidRetention(u32, u32),
  HistoryInvalidDate(String),
  HistorySaveFailed(String),
  HistoryExportFailed(String),
  HistoryUnavailable,

  // --- [macros] macros de teclas: variantes aqui ---
  MacrosDisabled,
  MacrosUnavailable,
  MacrosTooMany(usize),
  MacroInvalidId(String),
  MacroDuplicateId(String),
  MacroInvalidName,
  /// (nome da macro)
  MacroInvalidDelay(String),
  /// (nome da macro)
  MacroNoSteps(String),
  /// (nome da macro, máximo)
  MacroTooManySteps(String, usize),
  /// (nome da macro, passo contando de 1, erro do passo)
  MacroInvalidStep(String, usize, Box<Msg>),
  MacroEmptyText,
  MacroAppNameTooLong,
  MacroInvalidWait,
  MacroNotFound(String),
  /// (nome da TV)
  MacroAlreadyRunning(String),
  MacroCancelled,
  /// (passo contando de 1, erro)
  MacroStepFailed(usize, Box<Msg>),
  // --- [schedules] agendamentos: variantes aqui ---
  ScheduleTooManyRules(usize),
  /// Nome (ou id) do agendamento.
  ScheduleInvalidRule(String),
  ScheduleInvalidTime(String),
  ScheduleNoDays(String),
  /// Nome do dispositivo que não é TV (sintonizar canal).
  ScheduleNotTv(String),
  ScheduleNoDevices,
  ScheduleUnknownRule,
  /// Nome (salvo na regra) da macro que não existe mais.
  ScheduleMacroMissing(String),

  // --- [notifications] notificações do Windows: variantes aqui ---
  NotificationFailed(String),
  NotifyTestTitle,
  NotifyTestBody,
  NotifyTvOnTitle,
  /// (dispositivo)
  NotifyTvOnBody(String),
  NotifyTvOffTitle,
  /// (dispositivo)
  NotifyTvOffBody(String),
  NotifyParentalLimitTitle,
  /// (app, dispositivo)
  NotifyParentalLimitBody(String, String),
  NotifySleepTimerTitle,
  /// (dispositivo, tempo restante já formatado)
  NotifySleepTimerWarning(String, String),
  NotifySleepTimerPowerOff(String),
  NotifySleepTimerHome(String),
  NotifySleepTimerFailed(String),
  /// (programa, canal)
  NotifyProgramStarted(String, String),
  /// (nome do agendamento)
  NotifyScheduleOkTitle(String),
  /// (nome do agendamento)
  NotifyScheduleFailedTitle(String),
  /// (dispositivo)
  NotifyScheduleOkBody(String),
  /// (dispositivo, erro)
  NotifyScheduleFailedBody(String, String),
  NotifyMacroOkTitle,
  NotifyMacroCancelledTitle,
  NotifyMacroFailedTitle,
  /// (macro, dispositivo)
  NotifyMacroBody(String, String),
  /// (macro, dispositivo, erro)
  NotifyMacroFailedBody(String, String, String),

  // --- [integrations] API local + MQTT: variantes aqui ---
  IntegrationInvalidPort,
  IntegrationInvalidToken,
  /// (porta)
  IntegrationPortInUse(u16),
  IntegrationBindFailed(String),
  MqttHostRequired,
  MqttInvalidHost,
  MqttInvalidBaseTopic,
  MqttFieldTooLong,
  MqttConnectFailed(String),
  MqttAuthFailed,
  MqttTimeout,
  /// (comando recebido)
  MqttInvalidCommand(String),
}

/// Escolhe o texto do idioma.
fn pick(lang: Lang, pt: &str, en: &str) -> String {
  match lang {
    Lang::PtBr => pt.to_string(),
    Lang::En => en.to_string(),
  }
}

impl Msg {
  /// Texto da mensagem no idioma pedido.
  pub fn tr(&self, lang: Lang) -> String {
    use Lang::*;
    match self {
      // --- TV / ECP ---
      Msg::TvUnreachable => pick(lang, "TV não respondeu", "TV did not respond"),
      Msg::TvForbidden => pick(
        lang,
        "A TV recusou o comando (controle por apps limitado). No Roku, abra \
Configurações > Sistema > Configurações avançadas > Controle por apps móveis e escolha \"Permissivo\".",
        "The TV refused the command (mobile app control is limited). On the Roku, open \
Settings > System > Advanced system settings > Control by mobile apps and choose \"Permissive\".",
      ),
      Msg::TvHttpStatus(s) => match lang {
        PtBr => format!("A TV respondeu com erro HTTP {s}"),
        En => format!("The TV answered with HTTP error {s}"),
      },
      Msg::TvInvalidResponse(m) => match lang {
        PtBr => format!("Resposta inválida da TV: {m}"),
        En => format!("Invalid response from the TV: {m}"),
      },
      Msg::TvEmptyIcon => pick(
        lang,
        "Resposta inválida da TV: ícone vazio",
        "Invalid response from the TV: empty icon",
      ),
      Msg::InvalidIp(ip) => match lang {
        PtBr => format!("Endereço IP inválido: {ip}"),
        En => format!("Invalid IP address: {ip}"),
      },
      Msg::UnknownKey(k) => match lang {
        PtBr => format!("Tecla desconhecida: {k}"),
        En => format!("Unknown key: {k}"),
      },
      Msg::InvalidAppId(id) => match lang {
        PtBr => format!("Identificador de app inválido: {id}"),
        En => format!("Invalid app identifier: {id}"),
      },
      Msg::InvalidChannel(ch) => match lang {
        PtBr => format!("Canal inválido: {ch}"),
        En => format!("Invalid channel: {ch}"),
      },
      Msg::InvalidMediaType(t) => match lang {
        PtBr => format!("Tipo de mídia inválido: {t}"),
        En => format!("Invalid media type: {t}"),
      },
      Msg::InvalidContentId => pick(
        lang,
        "Identificador de conteúdo inválido (1 a 300 caracteres)",
        "Invalid content identifier (1 to 300 characters)",
      ),
      Msg::InvalidKeyword => pick(
        lang,
        "Termo de busca inválido (1 a 200 caracteres)",
        "Invalid search term (1 to 200 characters)",
      ),

      // --- Comandos ---
      Msg::TextTooLong => pick(
        lang,
        "Texto muito longo (máximo de 500 caracteres)",
        "Text too long (500 characters max)",
      ),
      Msg::IconCacheUnavailable => pick(
        lang,
        "Cache de ícones indisponível",
        "Icon cache unavailable",
      ),
      Msg::UnknownDevice(serial) => match lang {
        PtBr => format!("Dispositivo desconhecido: {serial}"),
        En => format!("Unknown device: {serial}"),
      },
      Msg::NoKnownMac(name) => match lang {
        PtBr => format!(
          "Nenhum endereço MAC conhecido para \"{name}\"; conecte-se à TV ligada ao menos uma vez."
        ),
        En => format!(
          "No known MAC address for \"{name}\"; connect to the TV while it is on at least once."
        ),
      },
      Msg::WolSendFailed => pick(
        lang,
        "Falha ao enviar o pacote Wake-on-LAN",
        "Failed to send the Wake-on-LAN packet",
      ),
      Msg::TrayIconNotFound => pick(
        lang,
        "Ícone da bandeja não encontrado",
        "Tray icon not found",
      ),
      Msg::TrayTooltipFailed(e) => match lang {
        PtBr => format!("Falha ao atualizar a dica da bandeja: {e}"),
        En => format!("Failed to update the tray tooltip: {e}"),
      },

      // --- Armazenamento ---
      Msg::AppDataDirUnavailable(e) => match lang {
        PtBr => format!("Pasta de dados do app indisponível: {e}"),
        En => format!("App data folder unavailable: {e}"),
      },
      Msg::DataDirCreateFailed(e) => match lang {
        PtBr => format!("Falha ao criar a pasta de dados: {e}"),
        En => format!("Failed to create the data folder: {e}"),
      },
      Msg::KnownSaveFailed(e) => match lang {
        PtBr => format!("Falha ao salvar dispositivos conhecidos: {e}"),
        En => format!("Failed to save known devices: {e}"),
      },
      Msg::KnownListUnavailable => pick(
        lang,
        "Lista de dispositivos conhecidos indisponível",
        "Known device list unavailable",
      ),
      Msg::SettingsUnavailable => pick(lang, "Configurações indisponíveis", "Settings unavailable"),
      Msg::SettingsSaveFailed(e) => match lang {
        PtBr => format!("Falha ao salvar as configurações: {e}"),
        En => format!("Failed to save settings: {e}"),
      },
      Msg::SettingsInvalid(e) => match lang {
        PtBr => format!("Configuração inválida: {e}"),
        En => format!("Invalid setting: {e}"),
      },

      // --- Bandeja ---
      Msg::TrayShow => pick(lang, "Mostrar", "Show"),
      Msg::TrayQuit => pick(lang, "Sair", "Quit"),

      // --- [devices]: braços aqui ---
      Msg::DeviceAliasInvalid(max) => match lang {
        PtBr => format!("Apelido inválido: use até {max} caracteres, sem quebras de linha"),
        En => format!("Invalid nickname: use up to {max} characters, no line breaks"),
      },
      Msg::DevicesInvalidSerial => pick(
        lang,
        "Número de série de dispositivo inválido",
        "Invalid device serial number",
      ),
      Msg::DevicesTooMany(max) => match lang {
        PtBr => format!("Dispositivos demais nas configurações (máximo de {max})"),
        En => format!("Too many devices in the settings ({max} max)"),
      },

      // --- [parental]: braços aqui ---
      Msg::ParentalTooManyRules(max) => match lang {
        PtBr => format!("Controle parental: no máximo {max} regras"),
        En => format!("Parental control: at most {max} rules"),
      },
      Msg::ParentalInvalidMinutes => pick(
        lang,
        "Controle parental: o limite diário deve ser de 1 a 1440 minutos",
        "Parental control: the daily limit must be 1 to 1440 minutes",
      ),
      Msg::ParentalInvalidResetHour => pick(
        lang,
        "Controle parental: a hora de virada do dia deve ser de 0 a 23",
        "Parental control: the day reset hour must be 0 to 23",
      ),
      Msg::ParentalInvalidRule => pick(
        lang,
        "Controle parental: regra inválida (TV, app ou identificador)",
        "Parental control: invalid rule (TV, app or identifier)",
      ),
      Msg::ParentalSaveFailed(e) => match lang {
        PtBr => format!("Falha ao salvar o uso do controle parental: {e}"),
        En => format!("Failed to save parental control usage: {e}"),
      },
      Msg::ParentalUnavailable => pick(
        lang,
        "Controle parental indisponível",
        "Parental control unavailable",
      ),

      // --- [shortcuts]: braços aqui ---
      Msg::ShortcutInvalid(a) => match lang {
        PtBr => format!("Atalho inválido: {a}"),
        En => format!("Invalid shortcut: {a}"),
      },
      Msg::ShortcutNeedsModifier(a) => match lang {
        PtBr => format!("O atalho {a} precisa de Ctrl, Alt ou Win"),
        En => format!("Shortcut {a} needs Ctrl, Alt or Win"),
      },
      Msg::ShortcutDuplicate(a, first, second) => match lang {
        PtBr => format!("O atalho {a} está repetido ({first} e {second})"),
        En => format!("Shortcut {a} is used twice ({first} and {second})"),
      },
      Msg::ShortcutInUse => pick(
        lang,
        "Não foi possível registrar: em uso por outro programa ou reservado pelo Windows",
        "Could not register: in use by another program or reserved by Windows",
      ),
      Msg::ShortcutTargetInvalid => pick(lang, "TV alvo inválida", "Invalid target TV"),
      Msg::AutostartFailed(e) => match lang {
        PtBr => format!("Falha ao ajustar a inicialização com o Windows: {e}"),
        En => format!("Failed to update start with Windows: {e}"),
      },
      // --- [sleepTimer]: braços aqui ---
      Msg::SleepTimerDisabled => pick(
        lang,
        "O timer de desligar está desativado nas Configurações",
        "The sleep timer is turned off in Settings",
      ),
      Msg::SleepTimerInvalidMinutes => pick(
        lang,
        "Timer de desligar: escolha de 1 a 1440 minutos",
        "Sleep timer: choose 1 to 1440 minutes",
      ),
      Msg::SleepTimerInvalidWarning => pick(
        lang,
        "Timer de desligar: o aviso deve ser de até 15 minutos",
        "Sleep timer: the warning must be at most 15 minutes",
      ),
      Msg::SleepTimerUnavailable => pick(
        lang,
        "Timer de desligar indisponível",
        "Sleep timer unavailable",
      ),
      // --- [updater]: braços aqui ---
      Msg::UpdateNoInternet => pick(
        lang,
        "Não foi possível verificar atualizações: sem conexão com a internet",
        "Could not check for updates: no internet connection",
      ),
      Msg::UpdateSignatureInvalid => pick(
        lang,
        "A assinatura da atualização é inválida; a instalação foi cancelada por segurança",
        "The update signature is invalid; installation was cancelled for safety",
      ),
      Msg::UpdateNotAvailable => pick(
        lang,
        "Nenhuma atualização disponível",
        "No update available",
      ),
      Msg::UpdateAlreadyInstalling => pick(
        lang,
        "A atualização já está sendo instalada",
        "The update is already being installed",
      ),
      Msg::UpdateFailed(e) => match lang {
        PtBr => format!("Falha na atualização: {e}"),
        En => format!("Update failed: {e}"),
      },

      // --- [diagnostics]: braços aqui ---
      Msg::DiagnosticsLogDirUnavailable(e) => match lang {
        PtBr => format!("Pasta de logs indisponível: {e}"),
        En => format!("Log folder unavailable: {e}"),
      },
      Msg::DiagnosticsDownloadDirUnavailable => pick(
        lang,
        "Pasta Downloads não encontrada",
        "Downloads folder not found",
      ),
      Msg::DiagnosticsOpenFailed(e) => match lang {
        PtBr => format!("Não foi possível abrir no Explorer: {e}"),
        En => format!("Could not open in Explorer: {e}"),
      },
      Msg::DiagnosticsExportFailed(e) => match lang {
        PtBr => format!("Falha ao exportar os logs: {e}"),
        En => format!("Failed to export logs: {e}"),
      },

      // --- [history]: braços aqui ---
      Msg::HistoryInvalidRetention(min, max) => match lang {
        PtBr => format!("Histórico de uso: guarde de {min} a {max} dias"),
        En => format!("Usage history: keep {min} to {max} days"),
      },
      Msg::HistoryInvalidDate(d) => match lang {
        PtBr => format!("Histórico de uso: data inválida: {d}"),
        En => format!("Usage history: invalid date: {d}"),
      },
      Msg::HistorySaveFailed(e) => match lang {
        PtBr => format!("Falha ao salvar o histórico de uso: {e}"),
        En => format!("Failed to save the usage history: {e}"),
      },
      Msg::HistoryExportFailed(e) => match lang {
        PtBr => format!("Falha ao exportar o histórico de uso: {e}"),
        En => format!("Failed to export the usage history: {e}"),
      },
      Msg::HistoryUnavailable => pick(
        lang,
        "Histórico de uso indisponível",
        "Usage history unavailable",
      ),

      // --- [macros]: braços aqui ---
      Msg::MacrosDisabled => pick(
        lang,
        "As macros estão desativadas nas Configurações",
        "Macros are turned off in Settings",
      ),
      Msg::MacrosUnavailable => pick(lang, "Macros indisponíveis", "Macros unavailable"),
      Msg::MacrosTooMany(max) => match lang {
        PtBr => format!("Macros: no máximo {max}"),
        En => format!("Macros: at most {max}"),
      },
      Msg::MacroInvalidId(id) => match lang {
        PtBr => format!("Macro com identificador inválido: {id}"),
        En => format!("Macro with an invalid identifier: {id}"),
      },
      Msg::MacroDuplicateId(id) => match lang {
        PtBr => format!("Identificador de macro repetido: {id}"),
        En => format!("Duplicate macro identifier: {id}"),
      },
      Msg::MacroInvalidName => pick(
        lang,
        "O nome da macro deve ter de 1 a 60 caracteres",
        "The macro name must have 1 to 60 characters",
      ),
      Msg::MacroInvalidDelay(name) => match lang {
        PtBr => format!("Macro \"{name}\": o intervalo entre passos deve ser de até 10000 ms"),
        En => format!("Macro \"{name}\": the delay between steps must be at most 10000 ms"),
      },
      Msg::MacroNoSteps(name) => match lang {
        PtBr => format!("Macro \"{name}\": adicione ao menos um passo"),
        En => format!("Macro \"{name}\": add at least one step"),
      },
      Msg::MacroTooManySteps(name, max) => match lang {
        PtBr => format!("Macro \"{name}\": no máximo {max} passos"),
        En => format!("Macro \"{name}\": at most {max} steps"),
      },
      Msg::MacroInvalidStep(name, step, e) => match lang {
        PtBr => format!("Macro \"{name}\", passo {step}: {}", e.tr(lang)),
        En => format!("Macro \"{name}\", step {step}: {}", e.tr(lang)),
      },
      Msg::MacroEmptyText => pick(lang, "Texto vazio", "Empty text"),
      Msg::MacroAppNameTooLong => pick(
        lang,
        "Nome de app muito longo (máximo de 100 caracteres)",
        "App name too long (100 characters max)",
      ),
      Msg::MacroInvalidWait => pick(
        lang,
        "A espera deve ser de 100 a 30000 ms",
        "The wait must be 100 to 30000 ms",
      ),
      Msg::MacroNotFound(id) => match lang {
        PtBr => format!("Macro não encontrada: {id}"),
        En => format!("Macro not found: {id}"),
      },
      Msg::MacroAlreadyRunning(device) => match lang {
        PtBr => format!("Já há uma macro em execução em {device}; cancele-a antes"),
        En => format!("A macro is already running on {device}; cancel it first"),
      },
      Msg::MacroCancelled => pick(lang, "Macro cancelada", "Macro cancelled"),
      Msg::MacroStepFailed(step, e) => match lang {
        PtBr => format!("Passo {step}: {}", e.tr(lang)),
        En => format!("Step {step}: {}", e.tr(lang)),
      },
      // --- [schedules]: braços aqui ---
      Msg::ScheduleTooManyRules(max) => match lang {
        PtBr => format!("Agendamentos: no máximo {max}"),
        En => format!("Schedules: at most {max}"),
      },
      Msg::ScheduleInvalidRule(name) => match lang {
        PtBr => format!("Agendamento inválido: {name}"),
        En => format!("Invalid schedule: {name}"),
      },
      Msg::ScheduleInvalidTime(time) => match lang {
        PtBr => format!("Horário inválido no agendamento (use HH:MM): {time}"),
        En => format!("Invalid schedule time (use HH:MM): {time}"),
      },
      Msg::ScheduleNoDays(name) => match lang {
        PtBr => format!("Escolha ao menos um dia da semana no agendamento \"{name}\""),
        En => format!("Choose at least one weekday for the schedule \"{name}\""),
      },
      Msg::ScheduleNotTv(name) => match lang {
        PtBr => format!("\"{name}\" não é uma TV: não dá para sintonizar canais"),
        En => format!("\"{name}\" is not a TV: it cannot tune channels"),
      },
      Msg::ScheduleNoDevices => pick(
        lang,
        "Nenhum dispositivo conhecido para este agendamento",
        "No known device for this schedule",
      ),
      Msg::ScheduleUnknownRule => pick(lang, "Agendamento não encontrado", "Schedule not found"),
      Msg::ScheduleMacroMissing(name) => match lang {
        PtBr => format!("A macro \"{name}\" não existe mais (foi excluída?); edite o agendamento"),
        En => format!("The macro \"{name}\" no longer exists (was it deleted?); edit the schedule"),
      },

      // --- [notifications]: braços aqui ---
      Msg::NotificationFailed(e) => match lang {
        PtBr => format!("Falha ao mostrar a notificação: {e}"),
        En => format!("Failed to show the notification: {e}"),
      },
      Msg::NotifyTestTitle => pick(lang, "RokuDeck", "RokuDeck"),
      Msg::NotifyTestBody => pick(
        lang,
        "As notificações estão funcionando.",
        "Notifications are working.",
      ),
      Msg::NotifyTvOnTitle => pick(lang, "TV ligou", "TV turned on"),
      Msg::NotifyTvOnBody(d) => match lang {
        PtBr => format!("{d} foi ligada."),
        En => format!("{d} was turned on."),
      },
      Msg::NotifyTvOffTitle => pick(lang, "TV desligou", "TV turned off"),
      Msg::NotifyTvOffBody(d) => match lang {
        PtBr => format!("{d} foi desligada ou saiu da rede."),
        En => format!("{d} was turned off or left the network."),
      },
      Msg::NotifyParentalLimitTitle => pick(lang, "Limite de tempo atingido", "Time limit reached"),
      Msg::NotifyParentalLimitBody(app, d) => match lang {
        PtBr => format!("{app} em {d}: o limite diário acabou."),
        En => format!("{app} on {d}: the daily limit is over."),
      },
      Msg::NotifySleepTimerTitle => pick(lang, "Timer de desligar", "Sleep timer"),
      Msg::NotifySleepTimerWarning(d, time) => match lang {
        PtBr => format!("{d}: o timer dispara em {time}."),
        En => format!("{d}: the timer goes off in {time}."),
      },
      Msg::NotifySleepTimerPowerOff(d) => match lang {
        PtBr => format!("{d}: comando de desligar enviado."),
        En => format!("{d}: power off command sent."),
      },
      Msg::NotifySleepTimerHome(d) => match lang {
        PtBr => format!("{d}: voltou à tela inicial."),
        En => format!("{d}: went back to the home screen."),
      },
      Msg::NotifySleepTimerFailed(d) => match lang {
        PtBr => format!("{d} não respondeu ao comando do timer."),
        En => format!("{d} did not respond to the timer command."),
      },
      Msg::NotifyProgramStarted(title, ch) => match lang {
        PtBr => format!("Começou: {title} ({ch})"),
        En => format!("Started: {title} ({ch})"),
      },
      Msg::NotifyScheduleOkTitle(name) => match lang {
        PtBr => format!("Agendamento executado: {name}"),
        En => format!("Schedule ran: {name}"),
      },
      Msg::NotifyScheduleFailedTitle(name) => match lang {
        PtBr => format!("Agendamento falhou: {name}"),
        En => format!("Schedule failed: {name}"),
      },
      Msg::NotifyScheduleOkBody(d) => match lang {
        PtBr => format!("{d}: concluído."),
        En => format!("{d}: done."),
      },
      Msg::NotifyScheduleFailedBody(d, e) => format!("{d}: {e}"),
      Msg::NotifyMacroOkTitle => pick(lang, "Macro concluída", "Macro finished"),
      Msg::NotifyMacroCancelledTitle => pick(lang, "Macro cancelada", "Macro cancelled"),
      Msg::NotifyMacroFailedTitle => pick(lang, "Macro falhou", "Macro failed"),
      Msg::NotifyMacroBody(m, d) => match lang {
        PtBr => format!("{m} em {d}."),
        En => format!("{m} on {d}."),
      },
      Msg::NotifyMacroFailedBody(m, d, e) => match lang {
        PtBr => format!("{m} em {d}: {e}"),
        En => format!("{m} on {d}: {e}"),
      },

      // --- [integrations]: braços aqui ---
      Msg::IntegrationInvalidPort => pick(
        lang,
        "Porta inválida: use um número de 1024 a 65535",
        "Invalid port: use a number from 1024 to 65535",
      ),
      Msg::IntegrationInvalidToken => pick(
        lang,
        "Token da API local inválido (gere um novo)",
        "Invalid local API token (generate a new one)",
      ),
      Msg::IntegrationPortInUse(p) => match lang {
        PtBr => format!("Porta {p} em uso por outro programa"),
        En => format!("Port {p} is in use by another program"),
      },
      Msg::IntegrationBindFailed(e) => match lang {
        PtBr => format!("Não foi possível abrir a porta: {e}"),
        En => format!("Could not open the port: {e}"),
      },
      Msg::MqttHostRequired => pick(
        lang,
        "MQTT: informe o endereço do broker",
        "MQTT: enter the broker address",
      ),
      Msg::MqttInvalidHost => pick(
        lang,
        "MQTT: endereço do broker inválido (só o nome ou IP, sem mqtt://)",
        "MQTT: invalid broker address (host name or IP only, no mqtt://)",
      ),
      Msg::MqttInvalidBaseTopic => pick(
        lang,
        "MQTT: tópico base inválido (letras, números, _, - e /; sem + ou #)",
        "MQTT: invalid base topic (letters, digits, _, - and /; no + or #)",
      ),
      Msg::MqttFieldTooLong => pick(
        lang,
        "MQTT: usuário ou senha longos demais",
        "MQTT: user name or password too long",
      ),
      Msg::MqttConnectFailed(e) => match lang {
        PtBr => format!("Falha ao conectar ao broker MQTT: {e}"),
        En => format!("Could not connect to the MQTT broker: {e}"),
      },
      Msg::MqttAuthFailed => pick(
        lang,
        "Broker MQTT recusou o usuário ou a senha",
        "The MQTT broker rejected the user name or password",
      ),
      Msg::MqttTimeout => pick(
        lang,
        "O broker MQTT não respondeu a tempo",
        "The MQTT broker did not answer in time",
      ),
      Msg::MqttInvalidCommand(c) => match lang {
        PtBr => format!("Comando inválido: {c}"),
        En => format!("Invalid command: {c}"),
      },
    }
  }
}

/// Converte o erro de um `Result` em texto no idioma do usuário:
/// `ecp::validate_ip(&ip).tr_err(lang)?`.
pub trait TrResult<T> {
  fn tr_err(self, lang: Lang) -> Result<T, String>;
}

impl<T, E: Into<Msg>> TrResult<T> for Result<T, E> {
  fn tr_err(self, lang: Lang) -> Result<T, String> {
    self.map_err(|e| e.into().tr(lang))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn lang_from_code() {
    assert_eq!(Lang::from_code("pt-BR"), Lang::PtBr);
    assert_eq!(Lang::from_code("pt_PT"), Lang::PtBr);
    assert_eq!(Lang::from_code("PT"), Lang::PtBr);
    assert_eq!(Lang::from_code("en-US"), Lang::En);
    assert_eq!(Lang::from_code("es-ES"), Lang::En);
    assert_eq!(Lang::from_code("ptx"), Lang::En);
    assert_eq!(Lang::from_code(""), Lang::En);
    assert_eq!(Lang::PtBr.code(), "pt-BR");
    assert_eq!(Lang::En.code(), "en");
  }

  #[test]
  fn messages_in_both_languages() {
    assert_eq!(Msg::TvUnreachable.tr(Lang::PtBr), "TV não respondeu");
    assert_eq!(Msg::TvUnreachable.tr(Lang::En), "TV did not respond");
    assert_eq!(
      Msg::InvalidIp("x".into()).tr(Lang::PtBr),
      "Endereço IP inválido: x"
    );
    assert_eq!(
      Msg::InvalidIp("x".into()).tr(Lang::En),
      "Invalid IP address: x"
    );
    assert_eq!(Msg::TrayShow.tr(Lang::En), "Show");
    assert_eq!(Msg::TrayQuit.tr(Lang::PtBr), "Sair");
    assert!(Msg::TvForbidden.tr(Lang::PtBr).contains("Permissivo"));
    assert!(Msg::TvForbidden.tr(Lang::En).contains("Permissive"));
  }

  #[test]
  fn tr_err_converts_errors() {
    let r: Result<(), Msg> = Err(Msg::TextTooLong);
    assert_eq!(
      r.clone().tr_err(Lang::PtBr).unwrap_err(),
      "Texto muito longo (máximo de 500 caracteres)"
    );
    assert_eq!(
      r.tr_err(Lang::En).unwrap_err(),
      "Text too long (500 characters max)"
    );
  }
}
