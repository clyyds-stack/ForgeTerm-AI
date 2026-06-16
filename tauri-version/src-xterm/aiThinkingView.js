const DEFAULT_MESSAGE = "正在生成命令...";
const MAX_REQUEST_LENGTH = 88;

function compactRequest(request = "") {
  const normalized = String(request).replace(/\s+/g, " ").trim();
  if (normalized.length <= MAX_REQUEST_LENGTH) return normalized;
  return `${normalized.slice(0, MAX_REQUEST_LENGTH - 1)}…`;
}

export function createAiThinkingView(state = {}) {
  if (!state.active) {
    return {
      hidden: true,
      text: DEFAULT_MESSAGE
    };
  }

  const message = String(state.message || DEFAULT_MESSAGE).trim() || DEFAULT_MESSAGE;
  const request = compactRequest(state.request);

  return {
    hidden: false,
    text: request ? `${message}：${request}` : message
  };
}
