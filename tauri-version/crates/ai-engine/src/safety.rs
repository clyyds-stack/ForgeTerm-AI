#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSafety {
    pub risk_level: String,
    pub risk_note: String,
    pub interactive: bool,
    pub interactive_note: String,
}

pub fn classify_command_safety(command: &str) -> CommandSafety {
    let normalized = format!(" {} ", command.trim().to_lowercase());
    let interactive = is_interactive_or_streaming_command(&normalized);
    let interactive_note = if interactive {
        "交互式或流式命令，可能需要手动退出或继续输入。".to_string()
    } else {
        String::new()
    };

    let high_risk_fragments = [
        " rm ",
        " rm -",
        " chmod ",
        " chown ",
        " useradd ",
        " userdel ",
        " passwd ",
        " reboot",
        " shutdown",
        " poweroff",
        " docker rm",
        " docker stop",
        " docker restart",
        " systemctl restart ",
        " systemctl stop ",
        " systemctl start ",
        " systemctl enable ",
        " systemctl disable ",
        " sudo systemctl restart ",
        " sudo systemctl stop ",
        " sudo systemctl start ",
        " sudo systemctl enable ",
        " sudo systemctl disable ",
    ];

    if high_risk_fragments
        .iter()
        .any(|fragment| normalized.contains(fragment))
    {
        return CommandSafety {
            risk_level: "high".to_string(),
            risk_note:
                "高风险：该命令会修改服务、文件、用户或系统状态。执行前请仔细检查目标和参数。"
                    .to_string(),
            interactive,
            interactive_note,
        };
    }

    if interactive {
        return CommandSafety {
            risk_level: "medium".to_string(),
            risk_note: "中风险：该命令可能持续输出或进入交互模式。".to_string(),
            interactive,
            interactive_note,
        };
    }

    CommandSafety {
        risk_level: "low".to_string(),
        risk_note: "低风险：该命令看起来是只读诊断命令。".to_string(),
        interactive,
        interactive_note,
    }
}

fn is_interactive_or_streaming_command(normalized_command: &str) -> bool {
    normalized_command.contains(" journalctl -f")
        || normalized_command.contains(" tail -f")
        || normalized_command.contains(" top ")
        || normalized_command.contains(" htop ")
        || normalized_command.contains(" vim ")
        || normalized_command.contains(" vi ")
        || normalized_command.contains(" nano ")
        || normalized_command.contains(" mysql ")
        || normalized_command.contains(" psql ")
        || normalized_command.contains(" ssh ")
        || normalized_command.contains(" sudo su")
}
