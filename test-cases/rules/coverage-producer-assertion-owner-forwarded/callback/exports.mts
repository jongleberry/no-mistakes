export * from './unrelated.mts'
export { broken as failed } from './broken.mts'
export function verify() {}
export function* deferred() { yield 1 }
export const checks = { verify: () => true }
