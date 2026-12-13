import { readFileSync } from 'node:fs'

const Panel = class Internal {
  accessor value = readFileSync('src/panel.txt', 'utf8')
}

export function makePanel() {
  return new Panel()
}

class Base {
  accessor inherited = readFileSync('src/base.txt', 'utf8')
}

export class Child extends Base {}
