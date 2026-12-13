import { readFileSync } from 'node:fs'

function named(name: string) {
  return () => { Reflect.set(globalThis, 'panelName', name) }
}

export class Keyed {
  @named(readFileSync('src/decorator.txt', 'utf8'))
  accessor [readFileSync('src/key.txt', 'utf8')] = 1
  static accessor active = readFileSync('src/static.txt', 'utf8')
}
