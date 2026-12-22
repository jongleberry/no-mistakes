import { read } from 'db'
type Prefix = 'cats' | 'dogs'
function select(prefix: Prefix) {
  return `SELECT * FROM ${prefix}_batches`
}
export async function alias(prefix: Prefix) {
  return read(select(prefix))
}
export async function ternary(admin: boolean) {
  const prefix = admin ? 'cats' : 'dogs'
  return read(select(prefix))
}
export async function text(prefix: string) {
  return read(select(prefix))
}
export async function openArm(admin: boolean, other: string) {
  const prefix = admin ? 'cats' : other
  return read(select(prefix))
}
export async function mutable(admin: boolean) {
  let prefix = admin ? 'cats' : 'dogs'
  prefix = next()
  return read(select(prefix))
}
export async function written(prefix: Prefix) {
  prefix = next()
  return read(select(prefix))
}
