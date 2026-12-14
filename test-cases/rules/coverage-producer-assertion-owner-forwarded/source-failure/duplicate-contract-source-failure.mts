import { equal } from 'node:assert/strict'
import { spawnSync } from 'node:child_process'

export function modeledDispatch(run: (command: string) => unknown) { run('checks') }
export function contractOwner() { equal(1, 1) }
export function directly() { modeledDispatch(spawnSync) }

const jobs = { one: [spawnSync] } as const
export function throughTable(key: keyof typeof jobs) {
  for (const runner of jobs[key]) modeledDispatch(runner)
}
