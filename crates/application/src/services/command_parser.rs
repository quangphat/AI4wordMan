use ai4wardman_domain::enums::{BotCommand, ParsedInput, ProviderType};

use crate::constants::commands::{
    CMD_AI, CMD_HELP, CMD_LIST, CMD_NEW, CMD_PROJECTS, CMD_REGISTER, CMD_START,
    COMMAND_MENTION_SEPARATOR, COMMAND_PREFIX, USAGE_AI,
};

/// Parses one Telegram text message into a command or a natural-language task.
pub fn parse_input(raw: &str) -> ParsedInput {
    let text = raw.trim();
    if text.is_empty() {
        return ParsedInput::Empty;
    }
    let Some(body) = text.strip_prefix(COMMAND_PREFIX) else {
        return ParsedInput::Text(text.to_string());
    };

    let head_len = body.find(char::is_whitespace).unwrap_or(body.len());
    let (head, rest) = body.split_at(head_len);
    // `/new@MyBot` → `new`
    let name = head
        .split(COMMAND_MENTION_SEPARATOR)
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    // Keep the original line breaks of the argument text (it may be a prompt).
    let rest = rest.trim();

    match name.as_str() {
        CMD_START => ParsedInput::Command(BotCommand::Start),
        CMD_HELP => ParsedInput::Command(BotCommand::Help),
        CMD_PROJECTS => ParsedInput::Command(BotCommand::Projects),
        CMD_LIST => ParsedInput::Command(BotCommand::List),
        CMD_REGISTER => ParsedInput::Command(BotCommand::Register(
            (!rest.is_empty()).then(|| rest.to_string()),
        )),
        CMD_NEW => ParsedInput::Command(BotCommand::New(
            (!rest.is_empty()).then(|| rest.to_string()),
        )),
        CMD_AI => parse_ai(rest),
        _ => ParsedInput::UnknownCommand(name),
    }
}

fn parse_ai(arguments: &str) -> ParsedInput {
    let mut words = arguments.split_whitespace();
    match (words.next(), words.next()) {
        (Some(provider), None) => provider
            .parse::<ProviderType>()
            .map(|provider| ParsedInput::Command(BotCommand::Ai(provider)))
            .unwrap_or(ParsedInput::InvalidUsage(USAGE_AI)),
        _ => ParsedInput::InvalidUsage(USAGE_AI),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_commands() {
        assert_eq!(
            parse_input("/projects"),
            ParsedInput::Command(BotCommand::Projects)
        );
        assert_eq!(parse_input("/list"), ParsedInput::Command(BotCommand::List));
        assert_eq!(
            parse_input(" /HELP "),
            ParsedInput::Command(BotCommand::Help)
        );
        assert_eq!(
            parse_input("/register@MyBot"),
            ParsedInput::Command(BotCommand::Register(None))
        );
        assert_eq!(
            parse_input("/start"),
            ParsedInput::Command(BotCommand::Start)
        );
    }

    #[test]
    fn parses_ai_provider() {
        assert_eq!(
            parse_input("/ai claude"),
            ParsedInput::Command(BotCommand::Ai(ProviderType::Claude))
        );
        assert_eq!(
            parse_input("/ai@MyBot Copilot"),
            ParsedInput::Command(BotCommand::Ai(ProviderType::Copilot))
        );
        assert_eq!(parse_input("/ai"), ParsedInput::InvalidUsage(USAGE_AI));
        assert_eq!(parse_input("/ai gpt"), ParsedInput::InvalidUsage(USAGE_AI));
        assert_eq!(
            parse_input("/ai claude extra"),
            ParsedInput::InvalidUsage(USAGE_AI)
        );
    }

    #[test]
    fn register_keeps_optional_path() {
        assert_eq!(
            parse_input("/register /Users/me/My App"),
            ParsedInput::Command(BotCommand::Register(Some("/Users/me/My App".into())))
        );
    }

    #[test]
    fn new_keeps_optional_multiline_prompt() {
        assert_eq!(
            parse_input("/new"),
            ParsedInput::Command(BotCommand::New(None))
        );
        assert_eq!(
            parse_input("/new fix the build\nthen run tests"),
            ParsedInput::Command(BotCommand::New(Some(
                "fix the build\nthen run tests".into()
            )))
        );
    }

    #[test]
    fn natural_language_unknown_and_empty() {
        assert_eq!(
            parse_input("Refactor the parser"),
            ParsedInput::Text("Refactor the parser".into())
        );
        assert_eq!(
            parse_input("/deploy"),
            ParsedInput::UnknownCommand("deploy".into())
        );
        assert_eq!(parse_input("   "), ParsedInput::Empty);
    }
}
