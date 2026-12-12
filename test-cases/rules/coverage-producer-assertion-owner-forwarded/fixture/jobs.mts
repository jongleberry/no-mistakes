import { equal } from 'node:assert/strict'
import { spawnSync, execSync, execFileSync } from 'node:child_process'

export function modeledDispatch(run: (command: string) => unknown) { run('checks') }
export function contractOwner() { equal(1, 1) }
export function directly() { modeledDispatch(spawnSync) }

const jobs = { one: [spawnSync] } as const
export function throughTable(key: keyof typeof jobs) {
  for (const runner of jobs[key]) modeledDispatch(runner)
}
const mixed = { one: [spawnSync, execSync] } as const
export function mixedTable(key: keyof typeof mixed) {
  for (const runner of mixed[key]) modeledDispatch(runner)
}

export function emptyOwner() {}
const incomplete = { one: [spawnSync, execFileSync] } as const
export function incompleteTable(key: keyof typeof incomplete) {
  for (const runner of incomplete[key]) modeledDispatch(runner)
}

const unmatched = { one: [execSync] } as const
export function unmatchedTable(key: keyof typeof unmatched) {
  for (const runner of unmatched[key]) modeledDispatch(runner)
}
