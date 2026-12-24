import { readdirSync } from 'node:fs'

export function listReports() {
  return readdirSync(process.env.REPORT_DIR ?? '')
}
