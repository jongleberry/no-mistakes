import { readFileSync } from 'node:fs'

export class StandbyPanel {
  accessor value = readFileSync('src/standby.txt', 'utf8')
}
