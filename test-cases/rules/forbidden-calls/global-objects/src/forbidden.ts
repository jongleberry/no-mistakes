export function start() {
  setTimeout(() => {}, 1);
  window.setTimeout(() => {}, 1);
  globalThis.setTimeout(() => {}, 1);
  self.setTimeout(() => {}, 1);
  global.setTimeout(() => {}, 1);
  window["setTimeout"](() => {}, 1);
  return globalThis.Math.random();
}
