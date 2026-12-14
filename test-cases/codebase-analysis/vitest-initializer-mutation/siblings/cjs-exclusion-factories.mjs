export function addLegacy() {
  return ["./cjs-legacy.config.mts"];
}

export function dropLegacy() {
  return ["!./cjs-legacy.config.mts"];
}
