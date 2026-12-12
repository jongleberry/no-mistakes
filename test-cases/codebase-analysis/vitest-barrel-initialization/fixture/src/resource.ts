import { readFileSync } from 'node:fs'
export const status = readFileSync('src/setting.txt', 'utf8').trim()
Reflect.set(globalThis, 'lampSetting', status)
