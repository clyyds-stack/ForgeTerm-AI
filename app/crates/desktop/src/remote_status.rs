use crate::backend::ServerProfile;
use russh::client;
use russh::keys::ssh_key;
use russh::{ChannelMsg, Disconnect};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default)]
pub struct ServerMetrics {
    pub cpu_percent: Option<f32>,
    pub memory_percent: Option<f32>,
    pub disk_percent: Option<f32>,
    pub rx_bytes_per_sec: Option<f32>,
    pub tx_bytes_per_sec: Option<f32>,
    pub load_average: Option<String>,
    pub updated_at_epoch: u64,
}

struct StatusClient;

impl client::Handler for StatusClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub fn fetch_metrics(server: ServerProfile) -> Result<ServerMetrics, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("server status runtime create failed: {error}"))?
        .block_on(fetch_metrics_async(server))
}

async fn fetch_metrics_async(server: ServerProfile) -> Result<ServerMetrics, String> {
    let output = run_exec(&server, metrics_command()).await?;
    parse_metrics(&output)
}

async fn run_exec(server: &ServerProfile, command: &str) -> Result<String, String> {
    let config = client::Config {
        inactivity_timeout: Some(Duration::from_secs(20)),
        keepalive_interval: Some(Duration::from_secs(10)),
        keepalive_max: 2,
        ..Default::default()
    };
    let mut session = client::connect(
        Arc::new(config),
        (server.host.as_str(), server.port),
        StatusClient,
    )
    .await
    .map_err(|error| format!("server status SSH connect failed: {error}"))?;

    let auth = session
        .authenticate_password(server.username.clone(), server.password.clone())
        .await
        .map_err(|error| format!("server status SSH auth failed: {error}"))?;
    if !auth.success() {
        return Err("server status SSH auth failed: invalid username or password".to_string());
    }

    let mut channel = session
        .channel_open_session()
        .await
        .map_err(|error| format!("server status session create failed: {error}"))?;
    channel
        .exec(true, command)
        .await
        .map_err(|error| format!("server status command start failed: {error}"))?;

    let mut output = Vec::new();
    let mut error_output = Vec::new();
    let mut exit_status = 0_u32;

    while let Some(msg) = channel.wait().await {
        match msg {
            ChannelMsg::Data { data } => output.extend_from_slice(&data),
            ChannelMsg::ExtendedData { data, .. } => error_output.extend_from_slice(&data),
            ChannelMsg::ExitStatus {
                exit_status: status,
            } => exit_status = status,
            ChannelMsg::Eof | ChannelMsg::Close => break,
            _ => {}
        }
    }

    let _ = channel.close().await;
    let _ = session
        .disconnect(Disconnect::ByApplication, "", "English")
        .await;

    if exit_status != 0 {
        let stderr = String::from_utf8_lossy(&error_output).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("server status command failed: exit {exit_status}")
        } else {
            stderr
        });
    }

    Ok(String::from_utf8_lossy(&output).to_string())
}

fn metrics_command() -> &'static str {
    r#"LC_ALL=C sh -c '
read cpu user nice system idle iowait irq softirq steal guest guest_nice < /proc/stat
total1=$((user+nice+system+idle+iowait+irq+softirq+steal))
idle1=$((idle+iowait))
net1=$(awk -F"[: ]+" "NR>2 && \$2 != \"lo\" { rx += \$3; tx += \$11 } END { printf \"%s %s\", rx+0, tx+0 }" /proc/net/dev)
sleep 1
read cpu user nice system idle iowait irq softirq steal guest guest_nice < /proc/stat
total2=$((user+nice+system+idle+iowait+irq+softirq+steal))
idle2=$((idle+iowait))
net2=$(awk -F"[: ]+" "NR>2 && \$2 != \"lo\" { rx += \$3; tx += \$11 } END { printf \"%s %s\", rx+0, tx+0 }" /proc/net/dev)
dt=$((total2-total1))
di=$((idle2-idle1))
if [ "$dt" -gt 0 ]; then awk -v dt="$dt" -v di="$di" "BEGIN { printf \"CPU %.1f\n\", (dt-di)*100/dt }"; fi
set -- $net1; rx1=$1; tx1=$2
set -- $net2; rx2=$1; tx2=$2
awk -v rx1="$rx1" -v tx1="$tx1" -v rx2="$rx2" -v tx2="$tx2" "BEGIN { if (rx2 >= rx1 && tx2 >= tx1) printf \"NET %.1f %.1f\n\", rx2-rx1, tx2-tx1 }"
awk "/MemTotal:/ {total=\$2} /MemAvailable:/ {avail=\$2} END { if (total > 0) printf \"MEM %.1f\n\", (total-avail)*100/total }" /proc/meminfo
df -P / | awk "NR==2 { gsub(/%/, \"\", \$5); printf \"DISK %.1f\n\", \$5 }"
awk "{ print \"LOAD \" \$1 \" \" \$2 \" \" \$3 }" /proc/loadavg
'
"#
}

fn parse_metrics(output: &str) -> Result<ServerMetrics, String> {
    let mut metrics = ServerMetrics::default();
    for line in output.lines() {
        let mut parts = line.splitn(2, ' ');
        let key = parts.next().unwrap_or_default();
        let value = parts.next().unwrap_or_default().trim();
        match key {
            "CPU" => metrics.cpu_percent = parse_percent(value),
            "MEM" => metrics.memory_percent = parse_percent(value),
            "DISK" => metrics.disk_percent = parse_percent(value),
            "NET" => {
                let mut values = value.split_whitespace();
                metrics.rx_bytes_per_sec = values.next().and_then(parse_rate);
                metrics.tx_bytes_per_sec = values.next().and_then(parse_rate);
            }
            "LOAD" if !value.is_empty() => metrics.load_average = Some(value.to_string()),
            _ => {}
        }
    }
    metrics.updated_at_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();

    if metrics.cpu_percent.is_none()
        && metrics.memory_percent.is_none()
        && metrics.disk_percent.is_none()
        && metrics.rx_bytes_per_sec.is_none()
        && metrics.tx_bytes_per_sec.is_none()
        && metrics.load_average.is_none()
    {
        return Err("server status parse failed: no metrics returned".to_string());
    }

    Ok(metrics)
}

fn parse_percent(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .map(|percent| percent.clamp(0.0, 100.0))
}

fn parse_rate(value: &str) -> Option<f32> {
    value.parse::<f32>().ok().map(|rate| rate.max(0.0))
}
