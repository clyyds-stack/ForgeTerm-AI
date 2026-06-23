use crate::models::CommandSuggestionData;
use crate::safety::classify_command_safety;

pub fn suggest_local_command(input: &str) -> Option<CommandSuggestionData> {
    let normalized = normalize(input);
    let (command, explanation) = if contains_any(&normalized, &["当前位置", "当前目录", "在哪个目录", "pwd"]) {
        ("pwd", "查看当前所在目录。")
    } else if contains_any(&normalized, &["列出文件", "查看文件", "文件列表", "目录列表", "当前目录文件", "ls"]) {
        ("ls -la", "列出当前目录下的文件和隐藏文件。")
    } else if contains_any(&normalized, &["磁盘", "硬盘", "空间", "容量"]) {
        ("df -h", "查看磁盘分区和可用空间。")
    } else if contains_any(&normalized, &["内存", "memory", "mem"]) {
        ("free -h", "查看内存使用情况。")
    } else if contains_any(&normalized, &["cpu", "负载", "load"]) {
        ("uptime && top -bn1 | head -20", "查看系统负载和 CPU 占用概览。")
    } else if contains_any(&normalized, &["进程", "process", "ps"]) {
        ("ps aux --sort=-%cpu | head -20", "按 CPU 占用查看前 20 个进程。")
    } else if contains_any(&normalized, &["端口", "监听", "listen", "网络连接"]) {
        ("ss -tulpen", "查看当前监听端口和网络连接。")
    } else if contains_any(&normalized, &["系统信息", "系统版本", "发行版", "内核"]) {
        ("uname -a && cat /etc/os-release", "查看内核和 Linux 发行版信息。")
    } else if contains_any(&normalized, &["登录记录", "最近登录", "谁登录"]) {
        ("last -n 20", "查看最近 20 条登录记录。")
    } else if contains_any(&normalized, &["当前用户", "我是谁", "whoami"]) {
        ("whoami && id", "查看当前登录用户和用户权限信息。")
    } else if contains_any(&normalized, &["环境变量", "env"]) {
        ("env | sort", "查看当前环境变量。")
    } else if contains_any(&normalized, &["docker 容器", "容器列表", "docker ps"]) {
        ("docker ps -a", "查看 Docker 容器列表。")
    } else {
        return None;
    };

    let safety = classify_command_safety(command);
    Some(CommandSuggestionData {
        command: command.to_string(),
        explanation: explanation.to_string(),
        risk_level: safety.risk_level,
        risk_note: safety.risk_note,
        interactive: safety.interactive,
        interactive_note: safety.interactive_note,
    })
}

fn normalize(input: &str) -> String {
    input
        .trim()
        .to_lowercase()
        .replace(['，', '。', '？', '?', '！', '!'], " ")
}

fn contains_any(input: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| input.contains(needle))
}
