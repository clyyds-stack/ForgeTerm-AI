export function classifyTerminalInput(input) {
  const value = input.trim();
  if (!value) return "empty";
  if (isShortConfirmation(value)) return "shell-command";
  if (/[\u4e00-\u9fff]/.test(value)) return "natural-language";
  return "shell-command";
}

function isShortConfirmation(value) {
  return /^(是|好|嗯|嗯嗯|可以|确认|继续|不要|取消|否|不用)$/.test(value);
}
