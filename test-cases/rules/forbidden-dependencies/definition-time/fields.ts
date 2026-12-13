import { readFileSync } from 'node:fs'

class Panel {
  [readFileSync('key.json', 'utf8')] = readFileSync('value.json', 'utf8')
}
