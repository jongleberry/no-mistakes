import { mkdtempSync as allocate, readdirSync } from "node:fs"
const cleanup = []
export function create() {
  const dir = allocate("example-")
  cleanup.push(dir)
  return dir
}
export function alternate() {
  const dir = allocate("example-")
  if (flag) return "."
  return dir
}
export function mutable() {
  let dir = allocate("example-")
  dir = "."
  return dir
}
export function buffer() {
  const dir = allocate("example-", "buffer")
  return dir
}
export function shadow() {
  const allocate = () => "."
  const dir = allocate("example-")
  return dir
}
export function inspect(dir) { return readdirSync(dir) }
export function branch(dir) { return readdirSync(dir) }
export function early(dir) { return readdirSync(dir) }
export function optional(dir) { return readdirSync(dir) }
export function reassigned(dir) { return readdirSync(dir) }
export function updated(dir) { return readdirSync(dir) }
export function bytes(dir) { return readdirSync(dir) }
export function substitute(dir) { return readdirSync(dir) }
