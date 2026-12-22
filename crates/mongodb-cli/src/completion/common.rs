use crate::args::{Language, SkillTarget};
use clap::ValueEnum;
use clap::{
    Arg, Command,
    builder::{PossibleValue, PossibleValuesParser},
};

fn label(context: &str, token: &str, language: Language) -> Option<&'static str> {
    let (en, zh) = match (context, token) {
        ("root", "init") => ("Set up a connection", "交互配置连接"),
        ("root", "doctor") => ("Check connection health", "检查连接状态"),
        ("root", "auth") => ("Manage credentials", "管理凭据"),
        ("root", "profile") => ("Manage profiles", "管理 profile"),
        ("root", "config") => ("Manage configuration", "管理配置"),
        ("root", "skills") => ("Manage agent Skills", "管理 Agent Skill"),
        ("root", "skill") => ("Manage agent Skills", "管理 Agent Skill"),
        ("root", "completion") => ("Generate shell completions", "生成 Shell 补全脚本"),
        ("root", "version") => ("Show the CLI version", "显示 CLI 版本"),
        ("root", "help") => ("Show command help", "显示命令帮助"),
        ("profile", "list") => ("List saved profiles", "列出已保存的 profile"),
        ("profile", "show") => ("Show profile details", "显示 profile 详情"),
        ("profile", "add") => ("Add a profile", "添加 profile"),
        ("profile", "update") => ("Update a profile", "更新 profile"),
        ("profile", "remove") => ("Remove a profile", "删除 profile"),
        ("profile", "use") => ("Select the current profile", "选择当前 profile"),
        ("config", "path") => ("Show the configuration file path", "显示配置文件路径"),
        ("config", "show") => ("Show configuration", "显示配置"),
        ("config", "use") => ("Select the current profile", "选择当前 profile"),
        ("config", "set") => ("Change a configuration setting", "修改配置项"),
        ("auth", "status") => ("Show the credential source", "显示凭据来源"),
        ("auth", "check") => ("Verify credentials", "验证凭据"),
        ("auth", "login") => ("Save credentials", "保存凭据"),
        ("auth", "logout") => ("Remove saved credentials", "移除已保存的凭据"),
        ("skills", "status") => ("Check installed Skill files", "检查已安装的 Skill 文件"),
        ("skills", "install") => ("Install or update Skills", "安装或更新 Skill"),
        ("skills", "show") => ("Show the bundled Skill", "显示随包 Skill"),
        ("flags", "--profile") => ("Select a profile", "选择 profile"),
        ("flags", "--config-file") => ("Select the configuration file", "选择配置文件"),
        ("flags", "--output") => ("Select the output format", "选择输出格式"),
        ("flags", "--out-file") => ("Save output to a regular file", "保存输出到普通文件"),
        ("flags", "--raw") => ("Print only the JSON payload", "只输出 JSON 数据"),
        ("flags", "--json") => ("Print JSON", "输出 JSON"),
        ("flags", "--timeout-seconds") => ("Set the timeout in seconds", "设置超时秒数"),
        ("flags", "--dry-run") => ("Preview without executing", "预览而不执行"),
        ("flags", "--target") => ("Select an agent", "选择 Agent"),
        ("flags", "--migrate") => ("Migrate stored credentials", "迁移已保存的凭据"),
        ("flags", "--no-verify") => ("Skip connection verification", "跳过连接验证"),
        ("flags", "--no-update-check") => ("Skip the update check", "跳过更新检查"),
        ("flags", "--help") => ("Show command help", "显示命令帮助"),
        ("flags", "--version") => ("Show the CLI version", "显示 CLI 版本"),
        ("config.set", "language") => ("Completion language", "补全语言"),
        ("config.set", "default-profile") => ("Default profile", "默认 profile"),
        ("config.set", "credential-store") => ("Credential store", "凭据存储"),
        ("language", "en") => ("English", "英文"),
        ("language", "zh") => ("Chinese", "中文"),
        ("credential-store", "keychain") => ("System keychain", "系统钥匙串"),
        ("credential-store", "file") => ("Private local file", "本地私有文件"),
        ("output", "auto") => ("Choose automatically", "自动选择"),
        ("output", "json") => ("JSON envelope", "JSON 封装"),
        ("output", "raw") => ("JSON payload", "JSON 数据"),
        ("output", "table") => ("Table", "表格"),
        ("output", "text") => ("Text", "文本"),
        ("skills", "targets") => (
            "List Skill targets and directories",
            "列出 Skill 目标和目录",
        ),
        ("flags", "--check") => ("Exit 1 unless all Skills match", "Skill 有差异时返回 1"),
        ("flags", "--dir") => ("Choose a skills root directory", "指定 Skill 根目录"),
        ("target", "all" | "both") => ("Shared skills and Claude Code", "共享目录和 Claude Code"),
        ("target", "claude") => ("Claude Code only", "仅 Claude Code"),
        ("target", name) => {
            if SkillTarget::from_str(name, false).ok()?.shared() {
                ("Shared skills directory", "共享 Skill 目录")
            } else {
                ("Dedicated skills directory", "专属 Skill 目录")
            }
        }
        ("credential-store", "security") => (
            "macOS keychain via security",
            "通过 security 访问 macOS 钥匙串",
        ),
        _ => return None,
    };
    Some(if language == Language::Zh { zh } else { en })
}

fn menu_arg(mut arg: Arg, context: &str, lang: Language) -> Arg {
    let long = arg.get_long().map(str::to_owned);
    let group = match (long.as_deref(), context, arg.get_id().as_str()) {
        (Some("output"), _, _) => Some(("output", &["auto", "json", "raw", "table", "text"][..])),
        (Some("target"), "skills.status" | "skills.install", _) => {
            let choices = SkillTarget::value_variants()
                .iter()
                .filter_map(|item| item.to_possible_value())
                .map(|v| {
                    let help = label("target", v.get_name(), lang).expect("completion label");
                    v.help(help)
                });
            arg = arg.value_parser(PossibleValuesParser::new(choices));
            None
        }
        (None, "config.set.language", "value") => Some(("language", &["en", "zh"][..])),
        (None, "config.set.credential-store", "value") => {
            Some(("credential-store", &["keychain", "security", "file"][..]))
        }
        _ => None,
    };
    if let Some(name) = long.as_deref() {
        let token = if name == "timeout" {
            "--timeout-seconds".to_owned()
        } else {
            format!("--{name}")
        };
        if let Some(description) = label("flags", &token, lang) {
            arg = arg.help(description);
        }
    }
    if let Some((group, values)) = group {
        let choices = values.iter().map(|&value| {
            PossibleValue::new(value).help(label(group, value, lang).expect("completion label"))
        });
        arg = arg.value_parser(PossibleValuesParser::new(choices));
    }
    arg
}

pub(super) fn apply(command: Command, parent: &str, lang: Language) -> Command {
    let name = command.get_name();
    let context = match parent {
        "" => "root".to_owned(),
        "root" => name.to_owned(),
        _ => format!("{parent}.{name}"),
    };
    let command = if let Some(description) = label(parent, name, lang) {
        command.about(description)
    } else {
        command
    };
    command
        .mut_args(|arg| menu_arg(arg, &context, lang))
        .mut_subcommands(|sub| apply(sub, &context, lang))
}
