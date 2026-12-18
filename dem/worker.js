// Lee la repetición en segundo plano para no congelar la página.
import init, { parse } from './demparse.js';
let ready = null;
self.onmessage = async (e) => {
  try {
    ready = ready || init();
    await ready;
    const json = parse(new Uint8Array(e.data));
    self.postMessage({ ok: true, json });
  } catch (err) {
    self.postMessage({ ok: false, err: String((err && err.message) || err) });
  }
};
