import { readFileSync } from 'node:fs'

export function loadBoot() {
  return import('./local-boot')
}

export function loadRequired() {
  return require('./local-required.cjs')
}

export function loadConfig() {
  return (() => require('./config.json'))()
}

export function loadSetting() {
  return readFileSync('src/setting.txt', 'utf8').trim()
}
