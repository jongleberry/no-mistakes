export function start() {}
export function runner() {
  start();
}
export function noop() {
  const start = () => {};
  start();
}
