export function loadBoot() {
  return import('./local-boot')
}

export function loadRequired() {
  return require('./local-required.cjs')
}
