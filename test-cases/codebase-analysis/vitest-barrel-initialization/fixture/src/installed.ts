import { readFileSync } from 'node:fs'

class Installed {
  accessor value = readFileSync('src/installed.txt', 'utf8')
}

export const installed = new Installed()
