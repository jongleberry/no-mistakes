import { readFileSync } from 'node:fs'

class Panel {
  accessor value = readFileSync('src/panel.txt', 'utf8')
}

export function makePanel() {
  return new Panel()
}
