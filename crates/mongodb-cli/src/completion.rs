use clap::{Command, ValueHint};
use clap_complete::Shell;

/// Generate from the parser's command tree without reading credentials; disabled Atlas tool
/// groups and flags are left out.
pub fn generate(shell: Shell) -> String {
    generate_for(shell, None)
}

pub fn generate_for(shell: Shell, config_file: Option<&std::path::Path>) -> String {
    let mut command = crate::gate::completion_command(config_file);
    // Include Clap's generated help commands before applying compact menu metadata.
    command.build();
    let language = language_from(config_file);
    let mut command = completion_hints(command);
    if language == crate::args::Language::Zh {
        command = translate(command);
    }
    command = common::apply(command, "", language);
    if shell == Shell::Zsh {
        command = mark_profile_flags(command).mut_subcommands(|group| {
            let name = group.get_name().to_owned();
            if name != "profile" && name != "config" {
                return group;
            }
            group.mut_subcommands(|sub| {
                if name == "config" && sub.get_name() == "set" {
                    return sub.mut_subcommand("default-profile", |setting| {
                        setting.mut_arg("name", profile_marker)
                    });
                }
                if sub.get_name() == "use"
                    || (name == "profile" && matches!(sub.get_name(), "show" | "update" | "remove"))
                {
                    sub.mut_arg("name", profile_marker)
                } else {
                    sub
                }
            })
        });
    }
    // Some generators panic on writer errors. Generate in memory so stdout errors
    // (including a closed pipe) remain handled by the CLI's fallible output layer.
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut command, "mongodb-cli", &mut script);
    let script = String::from_utf8(script).expect("clap completion scripts contain UTF-8 text");
    if shell == Shell::Zsh {
        let action = "_mongodb_cli_saved_profiles";
        let mut script = script.replace("(__CLI_SAVED_PROFILE)", action);
        // Clap emits bare (a b c) actions. zsh displays those in columns unless
        // compadd receives both an explicit display array and the -l flag.
        let mut rows = String::with_capacity(script.len());
        for line in script.lines() {
            if let Some((spec, tail)) = line.rsplit_once(":(")
                && !tail.starts_with('(')
                && let Some((values, end)) = tail.split_once(")'")
            {
                rows.push_str(&format!("{spec}:{{ local -a choices=({values}); compadd \"$expl[@]\" -l -d choices -a choices }}'{end}\n"));
            } else {
                rows.push_str(line);
                rows.push('\n');
            }
        }
        // Redefine generated helpers too when the language changes in an open shell.
        script = rows
            .lines()
            .filter(|line| !line.starts_with("(( $+functions["))
            .collect::<Vec<_>>()
            .join("\n");
        script.push('\n');
        let current = if language == crate::args::Language::Zh {
            "zh"
        } else {
            "en"
        };
        let root = "_mongodb-cli() {";
        let check = r#"
    local -a _cli_config
    local -i i
    for ((i=2; i <= $#words; i++)); do
        case ${words[i]} in
            --) break ;;
            --config-file) [[ -n ${words[i+1]-} ]] && _cli_config=(--config-file "${words[i+1]}"); break ;;
            --config-file=*) _cli_config=(--config-file "${words[i]#*=}"); break ;;
        esac
    done
    local lang=$(command mongodb-cli __complete-language "${_cli_config[@]}" 2>/dev/null)
    if [[ -n $lang && $lang != CURRENT && -z ${_mongodb_cli_reloading-} ]]; then
        local _mongodb_cli_reloading=1
        source <(command mongodb-cli completion zsh "${_cli_config[@]}")
        _mongodb-cli "$@"
        return
    fi"#
        .replace("CURRENT", current);
        script = script.replacen(root, &format!("{root}{check}"), 1);
        let helper = r#"
zstyle ':completion:*:*:mongodb-cli(|-*):*' list-grouped no
zstyle ':completion:*:*:mongodb-cli(|-*):*' verbose yes
zstyle ':completion:*:*:mongodb-cli(|-*):*' file-list all
_mongodb_cli_saved_profiles() {
    local -a names expl
    names=("${(@f)$(command mongodb-cli __complete-profiles "${_cli_config[@]}" 2>/dev/null)}")
    [[ -n "$names[1]" ]] && _wanted values expl profile compadd -l -d names -a names
}
"#;
        return script.replacen(
            "autoload -U is-at-least",
            &format!("{helper}\nautoload -U is-at-least"),
            1,
        );
    }
    if shell == Shell::Bash {
        // clap_complete 4.6.9 uses `__` for the root name in its state transitions,
        // but `__subcmd__` for the root's hyphen in the generated case arms.
        // Normalize just that root prefix; nested commands and their hyphens keep
        // the generator's encoding. Real Bash candidate tests guard this workaround.
        script.replace("mongodb__subcmd__cli__subcmd__", "mongodb__cli__subcmd__")
    } else {
        script
    }
}

pub fn language_from(config_file: Option<&std::path::Path>) -> crate::args::Language {
    crate::dispatch::config_path(config_file)
        .ok()
        .and_then(|path| crate::config::ConfigFile::load(&path).ok())
        .map(|config| config.language)
        .unwrap_or_default()
}

mod chinese;
mod common;

fn translate(mut command: Command) -> Command {
    if let Some(label) = command
        .get_about()
        .and_then(|s| chinese::label(&s.to_string()))
    {
        command = command.about(label);
    }
    command
        .mut_args(
            |arg| match arg.get_help().and_then(|s| chinese::label(&s.to_string())) {
                Some(label) => arg.help(label),
                None => arg,
            },
        )
        .mut_subcommands(translate)
}

fn completion_hints(command: Command) -> Command {
    let command = if command.get_name() == "help" {
        command.about("Show command help")
    } else {
        command
    };
    command
        .mut_args(|argument| {
            if argument.get_action().takes_values()
                && argument.get_value_hint() == ValueHint::Unknown
            {
                // Arbitrary database names, JSON filters, and profile names are not local paths.
                argument.value_hint(ValueHint::Other)
            } else {
                argument
            }
        })
        .mut_subcommands(completion_hints)
}

fn profile_marker(arg: clap::Arg) -> clap::Arg {
    arg.value_parser(["__CLI_SAVED_PROFILE"])
}

fn mark_profile_flags(command: Command) -> Command {
    command
        .mut_args(|arg| {
            if arg.get_long() == Some("profile") {
                profile_marker(arg)
            } else {
                arg
            }
        })
        .mut_subcommands(mark_profile_flags)
}

/// Read local profile names for zsh without opening a credential store.
pub fn profiles_from(config_file: Option<&std::path::Path>) -> Vec<String> {
    crate::dispatch::config_path(config_file)
        .ok()
        .and_then(|path| crate::config::ConfigFile::load(&path).ok())
        .map(|config| {
            config
                .profiles
                .into_keys()
                .filter(|name| crate::config::validate_profile_name(name).is_ok())
                .collect()
        })
        .unwrap_or_default()
}
