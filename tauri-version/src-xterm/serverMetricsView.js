export function createServerMetricsView({
  invokeCommand,
  connectionState,
  isConnected,
  refreshIntervalMs = 5000,
  setText,
  setStatus
}) {
  let refreshTimer = null;
  let refreshInFlight = false;

  function toNumber(value) {
    const number = Number.parseFloat(value);
    return Number.isFinite(number) ? number : 0;
  }

  function formatRate(kibPerSecond) {
    const value = toNumber(kibPerSecond);
    if (value >= 1024) return `${(value / 1024).toFixed(1)} MB/s`;
    return `${value.toFixed(1)} KB/s`;
  }

  function setMetricBar(selector, percent) {
    const element = document.querySelector(selector);
    if (!element) return;
    const value = Math.round(Math.max(0, Math.min(100, percent)));
    element.style.width = `${value}%`;
    const progress = element.closest(".metric-bar");
    progress?.setAttribute("aria-valuenow", String(value));
  }

  function update(metrics = null) {
    if (!metrics) {
      setText("#metricCpu", "--%");
      setText("#metricMemory", "--");
      setText("#metricDisk", "--");
      setText("#metricTx", "-- KB/s");
      setText("#metricRx", "-- KB/s");
      setMetricBar("#metricCpuBar", 0);
      setMetricBar("#metricMemoryBar", 0);
      setMetricBar("#metricDiskBar", 0);
      return;
    }

    const cpu = toNumber(metrics.cpuUsagePercent);
    const memoryUsed = toNumber(metrics.memoryUsedGib);
    const memoryTotal = toNumber(metrics.memoryTotalGib);
    const diskUsed = toNumber(metrics.diskUsedGib);
    const diskTotal = toNumber(metrics.diskTotalGib);
    const memoryPercent = memoryTotal > 0 ? (memoryUsed / memoryTotal) * 100 : 0;
    const diskPercent = diskTotal > 0 ? (diskUsed / diskTotal) * 100 : 0;

    setText("#metricCpu", `${cpu.toFixed(0)}%`);
    setText("#metricMemory", `${memoryPercent.toFixed(0)}%`);
    setText("#metricDisk", `${diskPercent.toFixed(0)}%`);
    setText("#metricTx", formatRate(metrics.networkTxKibPerSec));
    setText("#metricRx", formatRate(metrics.networkRxKibPerSec));
    setMetricBar("#metricCpuBar", cpu);
    setMetricBar("#metricMemoryBar", memoryPercent);
    setMetricBar("#metricDiskBar", diskPercent);
  }

  async function refresh({ silent = false } = {}) {
    if (!isConnected()) {
      update(null);
      if (!silent) setStatus("未连接，无法读取服务器状态", "warning");
      return;
    }
    if (refreshInFlight) return;

    refreshInFlight = true;
    if (!silent) setStatus("正在读取服务器状态...", "connecting");
    try {
      const metrics = await invokeCommand("server_metrics_current");
      update(metrics);
      if (!silent) setStatus("服务器状态已刷新", connectionState());
    } catch (error) {
      setStatus(`读取服务器状态失败：${error}`, "error");
    } finally {
      refreshInFlight = false;
    }
  }

  function startAutoRefresh() {
    stopAutoRefresh();
    refresh({ silent: true });
    refreshTimer = window.setInterval(() => {
      refresh({ silent: true });
    }, refreshIntervalMs);
  }

  function stopAutoRefresh() {
    if (!refreshTimer) return;
    window.clearInterval(refreshTimer);
    refreshTimer = null;
  }

  return {
    refresh,
    startAutoRefresh,
    stopAutoRefresh,
    update
  };
}
