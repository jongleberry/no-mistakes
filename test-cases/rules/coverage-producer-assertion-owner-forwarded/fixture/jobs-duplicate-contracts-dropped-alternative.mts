import { equal } from 'node:assert/strict'
import { execSync, spawnSync } from 'node:child_process'

export function uncertainOwner(dynamic?: () => void) { dynamic!() }
export function innerEmpty() {}

function runInner(cb: () => void) { cb() }
function runInnerExternal(run: (command: string) => unknown) { run('inner') }

const innerMissing = { one: [innerEmpty] } as const
const innerUnresolved = { one: [execSync] } as const

export function assertedWithMissingNestedTable(key: keyof typeof innerMissing) {
  equal(1, 1)
  for (const runner of innerMissing[key]) runInner(runner)
}

const twoLevelMissing = { one: [assertedWithMissingNestedTable] } as const
function runTwoLevel(cb: (key: keyof typeof innerMissing) => void) { cb('one') }

export function assertedWithTwoLevelMissingTable(key: keyof typeof twoLevelMissing) {
  equal(1, 1)
  for (const runner of twoLevelMissing[key]) runTwoLevel(runner)
}

export function assertedWithUnresolvedAndTwoLevelMissingTable(
  unresolvedKey: keyof typeof innerUnresolved,
  missingKey: keyof typeof twoLevelMissing,
) {
  equal(1, 1)
  for (const runner of innerUnresolved[unresolvedKey]) runInnerExternal(runner)
  for (const runner of twoLevelMissing[missingKey]) runTwoLevel(runner)
}

export function assertedWithOnlyUnresolvedTable(key: keyof typeof innerUnresolved) {
  equal(1, 1)
  for (const runner of innerUnresolved[key]) runInnerExternal(runner)
}

export function directMissingNestedDispatch(run: (command: string) => unknown) { run('nested') }
export function assertedWithDirectContractMissingNested() {
  equal(1, 1)
  directMissingNestedDispatch(spawnSync)
}

const twoLevelDirectMissing = { one: [assertedWithDirectContractMissingNested] } as const
function runDirectNested(cb: () => void) { cb() }

export function assertedWithUnresolvedAndDirectMissingNested(
  unresolvedKey: keyof typeof innerUnresolved,
  missingKey: keyof typeof twoLevelDirectMissing,
) {
  equal(1, 1)
  for (const runner of innerUnresolved[unresolvedKey]) runInnerExternal(runner)
  for (const runner of twoLevelDirectMissing[missingKey]) runDirectNested(runner)
}

export function droppedDispatch(run: (command: string) => unknown) { run('checks') }
export function stillUnresolvedDispatch(run: (command: string) => unknown) { run('checks') }
export function twoLevelDirectDroppedDispatch(run: (command: string) => unknown) { run('checks') }

export function localAssertWithDroppedAlternative() {
  equal(1, 1)
  droppedDispatch(spawnSync)
}

export function localAssertWithStillUnresolvedAlternative() {
  equal(1, 1)
  stillUnresolvedDispatch(spawnSync)
}

export function localAssertWithTwoLevelDirectDroppedAlternative() {
  equal(1, 1)
  twoLevelDirectDroppedDispatch(spawnSync)
}
