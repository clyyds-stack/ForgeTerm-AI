export function createWindowControlsView({ getAppWindow, fitTerminal, setStatus }) {
  function bindWindowDrag(element) {
    element?.addEventListener("mousedown", async (event) => {
      if (event.button !== 0) return;
      if (event.target.closest("button, input, select, textarea, a, summary")) return;
      await getAppWindow().startDragging();
    });
  }

  function bindControls() {
    document.querySelector("#minimizeWindow")?.addEventListener("click", async () => {
      try {
        const appWindow = await getAppWindow();
        await appWindow.minimize();
      } catch (error) {
        setStatus(`最小化失败：${error}`, "error");
      }
    });

    document.querySelector("#maximizeWindow")?.addEventListener("click", async () => {
      try {
        const appWindow = await getAppWindow();
        if (await appWindow.isMaximized()) {
          await appWindow.unmaximize();
        } else {
          await appWindow.maximize();
        }
        setTimeout(fitTerminal, 120);
      } catch (error) {
        setStatus(`最大化失败：${error}`, "error");
      }
    });

    document.querySelector("#closeWindow")?.addEventListener("click", async () => {
      try {
        const appWindow = await getAppWindow();
        await appWindow.close();
      } catch (error) {
        setStatus(`关闭失败：${error}`, "error");
      }
    });
  }

  return {
    bindControls,
    bindWindowDrag
  };
}
