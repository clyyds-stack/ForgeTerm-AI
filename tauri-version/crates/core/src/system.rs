// ── Server Metrics Collection ────────────────────────────────

pub fn server_metrics_collection_command() -> &'static str {
    "cores=$(nproc 2>/dev/null || echo 1); \
read cpu user nice system idle iowait irq softirq steal guest guest_nice < /proc/stat; \
total1=$((user+nice+system+idle+iowait+irq+softirq+steal)); idle1=$((idle+iowait)); \
net1=$(awk -F'[: ]+' 'NR>2 && $2!=\"lo\" {rx+=$3; tx+=$11} END {printf \"%s %s\", rx+0, tx+0}' /proc/net/dev); set -- $net1; rx1=$1; tx1=$2; \
sleep 1; \
read cpu user nice system idle iowait irq softirq steal guest guest_nice < /proc/stat; \
total2=$((user+nice+system+idle+iowait+irq+softirq+steal)); idle2=$((idle+iowait)); \
net2=$(awk -F'[: ]+' 'NR>2 && $2!=\"lo\" {rx+=$3; tx+=$11} END {printf \"%s %s\", rx+0, tx+0}' /proc/net/dev); set -- $net2; rx2=$1; tx2=$2; \
cpu_usage=$(awk -v t1=$total1 -v t2=$total2 -v i1=$idle1 -v i2=$idle2 'BEGIN { if (t2==t1) print \"0.00\"; else printf \"%.2f\", (1-((i2-i1)/(t2-t1)))*100 }'); \
net_rx=$(awk -v a=$rx1 -v b=$rx2 'BEGIN { printf \"%.2f\", (b-a)/1024 }'); \
net_tx=$(awk -v a=$tx1 -v b=$tx2 'BEGIN { printf \"%.2f\", (b-a)/1024 }'); \
mem_used=$(free -m | awk '/Mem:/ { printf \"%.2f\", ($3/1024) }'); \
mem_total=$(free -m | awk '/Mem:/ { printf \"%.2f\", ($2/1024) }'); \
disk_used=$(df -BG / | awk 'NR==2 { gsub(\"G\", \"\", $3); printf \"%.2f\", $3 }'); \
disk_total=$(df -BG / | awk 'NR==2 { gsub(\"G\", \"\", $2); printf \"%.2f\", $2 }'); \
load1=$(awk '{print $1}' /proc/loadavg); \
echo cpu_usage=$cpu_usage; echo cpu_cores=$cores; echo mem_used_gib=$mem_used; echo mem_total_gib=$mem_total; echo disk_used_gib=$disk_used; echo disk_total_gib=$disk_total; echo load1=$load1; echo net_rx_kib_s=$net_rx; echo net_tx_kib_s=$net_tx"
}

pub fn systemd_services_collection_command() -> &'static str {
    "systemctl list-units --type=service --all --no-legend --no-pager --plain"
}

pub fn process_snapshot_collection_command() -> &'static str {
    "ps -eo pid=,user=,pcpu=,pmem=,stat=,args= --sort=-pcpu | head -n 50"
}

// ── Terminal Output Utilities ────────────────────────────────

pub fn terminal_output_contains_password_prompt(output: &str) -> bool {
    let normalized = output.to_lowercase();
    // Standard SSH password/passphrase prompts
    normalized.contains("password:")
        || normalized.contains("password for")
        || normalized.contains("passphrase:")
        || normalized.contains("passphrase for key")
        // keyboard-interactive / 2FA
        || normalized.contains("verification code:")
        || normalized.contains("passcode:")
        || normalized.contains("pin:")
        || normalized.contains("otp:")
        // Chinese locale prompts
        || normalized.contains("\u{5bc6}\u{7801}:")       // 密码:
        || normalized.contains("\u{5bc6}\u{7801}\u{ff1a}") // 密码：
        // Generic login prompt (may precede password)
        || (normalized.contains("login as:") && normalized.contains("password"))
        // "login:" followed shortly by password context
        || normalized.contains("login:")
}

pub fn terminal_input_should_trigger_agent(input: &str) -> bool {
    let value = input.trim();
    if value.is_empty() {
        return false;
    }
    if value
        .chars()
        .any(|character| ('\u{4e00}'..='\u{9fff}').contains(&character))
    {
        return true;
    }
    if value.ends_with('?') || value.ends_with('？') {
        return true;
    }

    let lower = value.to_lowercase();
    let natural_language_markers = [
        "help me", "why", "how", "explain", "check", "diagnose", "analyze", "fix", "what is",
        "show me",
    ];
    if natural_language_markers
        .iter()
        .any(|marker| lower.contains(marker))
    {
        return true;
    }

    let command_heads = [
        "cat",
        "cd",
        "clear",
        "cp",
        "curl",
        "df",
        "dmesg",
        "docker",
        "du",
        "echo",
        "exit",
        "free",
        "grep",
        "head",
        "history",
        "journalctl",
        "kill",
        "less",
        "ls",
        "mkdir",
        "more",
        "mv",
        "nano",
        "netstat",
        "ping",
        "ps",
        "pwd",
        "rm",
        "sed",
        "service",
        "ss",
        "ssh",
        "sudo",
        "systemctl",
        "tail",
        "top",
        "touch",
        "uptime",
        "vi",
        "vim",
        "watch",
        "wget",
        "who",
        "whoami",
    ];
    let head = lower.split_whitespace().next().unwrap_or_default();
    if command_heads.contains(&head) {
        return false;
    }
    if value.starts_with("./") || value.starts_with('/') || value.starts_with('~') {
        return false;
    }
    if value.split_once('=').is_some_and(|(left, _)| {
        !left.is_empty()
            && left
                .chars()
                .all(|c| c == '_' || c.is_ascii_uppercase() || c.is_ascii_digit())
    }) {
        return false;
    }

    value.contains(' ')
}

// ── Terminal Output Diagnostics ──────────────────────────────

pub fn explain_terminal_output(command: &str, output: &str) -> String {
    let normalized_command = command.trim().to_lowercase();
    let normalized_output = output.to_lowercase();

    if normalized_output.contains("connection timed out")
        || normalized_output.contains("connect to host")
    {
        return "SSH connection timed out. Check the host IP, port, firewall, security group, routing, and sshd status on the target server.".to_string();
    }

    if normalized_output.contains("permission denied") {
        return "SSH authentication failed. Check the username, password, key path, and authorized_keys configuration.".to_string();
    }

    if normalized_output.contains("could not resolve hostname")
        || normalized_output.contains("name or service not known")
    {
        return "Hostname or DNS resolution failed. Check the hostname spelling or connect with the server IP address.".to_string();
    }

    if normalized_command.starts_with("df") {
        let usage = output
            .lines()
            .flat_map(|line| line.split_whitespace())
            .filter_map(|part| {
                let percent = part.strip_suffix('%')?;
                if percent.chars().all(|character| character.is_ascii_digit()) {
                    percent.parse::<u32>().ok()
                } else {
                    None
                }
            })
            .max()
            .map(|percent| format!("{percent}%"))
            .unwrap_or_else(|| "unknown".to_string());

        return format!(
            "Disk usage output. The highest usage is {usage}. Focus on Use% and mount points; clean logs/temp files or expand disk when usage approaches 80%."
        );
    }

    if normalized_command.starts_with("systemctl status") {
        if normalized_output.contains("inactive")
            || normalized_output.contains("dead")
            || normalized_output.contains("failed")
        {
            return "systemctl status output. The service is not running or is unhealthy. Check the Active line and recent logs before starting or restarting it.".to_string();
        }

        return "systemctl status output. Focus on Loaded, Active, and recent log lines. active/running usually means the service is running.".to_string();
    }

    "Terminal command output. Look for error, failed, denied, and other abnormal lines, then combine them with the command exit status.".to_string()
}

pub fn suggest_terminal_followup_commands(command: &str, output: &str) -> Vec<String> {
    let normalized_command = command.trim().to_lowercase();
    let normalized_output = output.to_lowercase();

    if normalized_output.contains("connection timed out")
        || normalized_output.contains("connect to host")
    {
        return vec![
            "systemctl status sshd --no-pager".to_string(),
            "ss -lntp | grep ':22'".to_string(),
            "sudo ufw status".to_string(),
        ];
    }

    if normalized_output.contains("permission denied") {
        return vec![
            "whoami".to_string(),
            "ls -la ~/.ssh".to_string(),
            "cat /etc/ssh/sshd_config | grep -E 'PasswordAuthentication|PubkeyAuthentication'"
                .to_string(),
        ];
    }

    if normalized_command.starts_with("df") || normalized_output.contains("no space left") {
        return vec![
            "df -h".to_string(),
            "du -xh /var/log 2>/dev/null | sort -h | tail -20".to_string(),
            "journalctl --disk-usage".to_string(),
        ];
    }

    if normalized_command.starts_with("systemctl status")
        || normalized_output.contains("failed")
        || normalized_output.contains("inactive")
    {
        return vec![
            "systemctl --failed --no-pager".to_string(),
            "journalctl -xe --no-pager | tail -80".to_string(),
            "systemctl status <service> --no-pager".to_string(),
        ];
    }

    vec![
        "uptime".to_string(),
        "free -h".to_string(),
        "df -h".to_string(),
    ]
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_agent_trigger_distinguishes_commands_from_natural_language() {
        assert!(terminal_input_should_trigger_agent("why is nginx down?"));
        assert!(terminal_input_should_trigger_agent("帮我看一下负载"));
        assert!(!terminal_input_should_trigger_agent(
            "systemctl status nginx"
        ));
        assert!(!terminal_input_should_trigger_agent("./deploy.sh"));
        assert!(!terminal_input_should_trigger_agent("ENV_VAR=value"));
    }
}
