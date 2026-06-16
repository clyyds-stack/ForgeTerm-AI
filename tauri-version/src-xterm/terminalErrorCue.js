const ERROR_PATTERNS = [
  /permission denied/i,
  /command not found/i,
  /no such file/i,
  /\bfailed\b/i,
  /\berror\b/i,
  /connection timed out/i,
  /could not resolve hostname/i
];

export function detectTerminalErrorCue(output) {
  if (!output.trim()) return "";
  return ERROR_PATTERNS.some((pattern) => pattern.test(output))
    ? "发现可能错误，可手动分析。"
    : "";
}
