import { resolve } from "node:path"

export function makeAliases() {
  return [
    { find: /^@workers\/(.*)$/, replacement: resolve(process.cwd(), "workers/$1") },
  ]
}
