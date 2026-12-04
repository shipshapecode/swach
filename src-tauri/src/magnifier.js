// hue-hunter's magnifier page talks to `window.magnifierAPI`, which its
// Electron preload provides. This is the same API over Tauri: frames arrive
// through `window.__hueHunter.frame` and input goes to `picker_input`.
(() => {
  const listeners = { position: [], grid: [] };
  const send = (input) =>
    window.__TAURI_INTERNALS__.invoke('picker_input', { input });

  window.__hueHunter = {
    frame(position, grid) {
      listeners.position.forEach((listener) => listener(position));
      listeners.grid.forEach((listener) => listener(grid));
    },
  };

  window.magnifierAPI = {
    send: {
      ready() {},
      colorSelected: () => send('select'),
      cancelled: () => send('cancel'),
      zoomDiameter: (delta) => send({ zoomDiameter: delta }),
      zoomDensity: (delta) => send({ zoomDensity: delta }),
    },
    on: {
      updatePosition(listener) {
        listeners.position.push(listener);
        return listener;
      },
      updatePixelGrid(listener) {
        listeners.grid.push(listener);
        return listener;
      },
    },
  };

  window.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') send('cancel');
  });
})();
