export function createTerminalSession(invokeCommand) {
  return {
    connect(config) {
      return invokeCommand("terminal_connect", { config });
    },
    write(data) {
      return invokeCommand("terminal_write", { data });
    },
    resize(cols, rows) {
      return invokeCommand("terminal_resize", { cols, rows });
    },
    disconnect() {
      return invokeCommand("terminal_disconnect");
    }
  };
}
