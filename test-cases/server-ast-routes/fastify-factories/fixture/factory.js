export function makeRoutes(config) {
  return async function () { return config }
}
export function makePlugin() {
  return async function () {}
}
export function makeWrapper() {
  return fn => fn
}
