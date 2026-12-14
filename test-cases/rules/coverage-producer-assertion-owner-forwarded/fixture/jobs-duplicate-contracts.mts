import { equal } from 'node:assert/strict'
import { execFileSync, execSync, spawnSync } from 'node:child_process'

export function contractOwner() { equal(1, 1) }
export function assertFirst() { equal(1, 1) }
export function emptyOwnerA() {}
export function emptyOwnerB() {}
export function emptyFirst() {}
export function zetaCutOff() { equal(1, 1) }
export function uncertainOwner(dynamic?: () => void) { dynamic!() }
export function* generatorOwner() { equal(1, 1) }
export function deepOwner() { deepLeaf() }
function deepLeaf() { equal(1, 1) }

function innerEmpty() {}
function runInner(cb: () => void) { cb() }
function runInnerExternal(run: (command: string) => unknown) { run('inner') }
const innerMissing = { one: [innerEmpty] } as const
const innerUnresolved = { one: [execSync] } as const
export function emptyWithMissingTable(key: keyof typeof innerMissing) {
  for (const runner of innerMissing[key]) runInner(runner)
}
export function emptyWithUnresolvedTable(key: keyof typeof innerUnresolved) {
  for (const runner of innerUnresolved[key]) runInnerExternal(runner)
}
export function assertedWithMissingTable(key: keyof typeof innerMissing) {
  equal(1, 1)
  for (const runner of innerMissing[key]) runInner(runner)
}
export function assertedWithUnresolvedTable(key: keyof typeof innerUnresolved) {
  equal(1, 1)
  for (const runner of innerUnresolved[key]) runInnerExternal(runner)
}

export function emptyDispatch(run: (command: string) => unknown) { run('checks') }
export function uncertainDispatch(run: (command: string) => unknown) { run('checks') }
export function generatorDispatch(run: (command: string) => unknown) { run('checks') }
export function onlyUncertainDispatch(run: (command: string) => unknown) { run('checks') }
export function onlyGeneratorDispatch(run: (command: string) => unknown) { run('checks') }
export function chainedDispatch(run: (command: string) => unknown) { run('checks') }
export function nestedDispatch(run: (command: string) => unknown) { run('checks') }
export function nestedUnresolvedDispatch(run: (command: string) => unknown) { run('checks') }
export function assertedMissingDispatch(run: (command: string) => unknown) { run('checks') }
export function assertedMissingSettledDispatch(run: (command: string) => unknown) { run('checks') }
export function assertedUnresolvedDispatch(run: (command: string) => unknown) { run('checks') }
export function nestedUncertainDispatch(run: (command: string) => unknown) { run('checks') }
export function distinctNestedDispatch(run: (command: string) => unknown) { run('checks') }
export function repeatedDispatch(run: (command: string) => unknown) { run('checks') }
export function budgetDispatch(run: (command: string) => unknown) { run('checks') }
export function budgetUnresolvedDispatch(run: (command: string) => unknown) { run('checks') }
export function depthDispatch(run: (command: string) => unknown) { run('checks') }
export function depthUnresolvedDispatch(run: (command: string) => unknown) { run('checks') }

function relay(run: (command: string) => unknown) { chainedDispatch(run) }

const spawnOnly = { one: [spawnSync] } as const
const spawnAndExecFile = { one: [spawnSync, execFileSync] } as const

export function bothEmptyDirect() { emptyDispatch(spawnSync) }
export function bothEmptyTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) emptyDispatch(runner)
}

export function provenAndUncertainDirect() { uncertainDispatch(spawnSync) }
export function provenAndUncertainTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) uncertainDispatch(runner)
}

export function provenAndGeneratorDirect() { generatorDispatch(spawnSync) }
export function provenAndGeneratorTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) generatorDispatch(runner)
}

export function emptyAndUncertainDirect() { onlyUncertainDispatch(spawnSync) }
export function emptyAndUncertainTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) onlyUncertainDispatch(runner)
}

export function emptyAndGeneratorDirect() { onlyGeneratorDispatch(spawnSync) }
export function emptyAndGeneratorTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) onlyGeneratorDispatch(runner)
}

export function chainedDirect() { relay(spawnSync) }
export function chainedTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) relay(runner)
}
export function chainedIncompleteTable(key: keyof typeof spawnAndExecFile) {
  for (const runner of spawnAndExecFile[key]) relay(runner)
}

export function nestedTableDirect() { nestedDispatch(spawnSync) }
export function nestedTableInAlternative(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) nestedDispatch(runner)
}

export function repeatedSameEmptyTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) repeatedDispatch(runner)
}

export function nodeCutoffSettledTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) budgetDispatch(runner)
}
export function nodeCutoffUnresolvedTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) budgetUnresolvedDispatch(runner)
}

export function depthCutoffSettledTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) depthDispatch(runner)
}
export function depthCutoffUnresolvedTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) depthUnresolvedDispatch(runner)
}

export function assertedBothEmptyTable(key: keyof typeof spawnOnly) {
  equal(1, 1)
  for (const runner of spawnOnly[key]) emptyDispatch(runner)
}

export function assertedEmptyAndUncertainTable(key: keyof typeof spawnOnly) {
  equal(1, 1)
  for (const runner of spawnOnly[key]) onlyUncertainDispatch(runner)
}

const repeatedMember = { one: [spawnSync, spawnSync] } as const
export function repeatedMemberTable(key: keyof typeof repeatedMember) {
  for (const runner of repeatedMember[key]) chainedDispatch(runner)
}

export function aEmptyOwner() {}
function zSetup() {}
export function competingDispatch(run: (command: string) => unknown) {
  zSetup()
  run('checks')
}
export function competingOrdinaryBudgetTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) competingDispatch(runner)
}

export function nestedUnresolvedTableDirect() { nestedUnresolvedDispatch(spawnSync) }
export function nestedUnresolvedTableInAlternative(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) nestedUnresolvedDispatch(runner)
}

export function assertedMissingTableWithEmptyDirect() { assertedMissingDispatch(spawnSync) }
export function assertedMissingTableWithEmptyTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) assertedMissingDispatch(runner)
}

export function assertedMissingTableWithContractDirect() { assertedMissingSettledDispatch(spawnSync) }
export function assertedMissingTableWithContractTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) assertedMissingSettledDispatch(runner)
}

export function assertedUnresolvedTableWithEmptyDirect() { assertedUnresolvedDispatch(spawnSync) }
export function assertedUnresolvedTableWithEmptyTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) assertedUnresolvedDispatch(runner)
}

export function nestedMissingAndUncertainDirect() { nestedUncertainDispatch(spawnSync) }
export function nestedMissingAndUncertainTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) nestedUncertainDispatch(runner)
}

export function distinctMemberWithNestedMissingTable(key: keyof typeof spawnAndExecFile) {
  for (const runner of spawnAndExecFile[key]) distinctNestedDispatch(runner)
}

export function directWithLocalAssertionAndUncertainAlternatives() {
  equal(1, 1)
  onlyUncertainDispatch(spawnSync)
}

export function localAssertAndMissingTableAlternative() {
  equal(1, 1)
  assertedMissingDispatch(spawnSync)
}

export function localAssertAndUnresolvedTableAlternative() {
  equal(1, 1)
  assertedUnresolvedDispatch(spawnSync)
}

const wrappedLocalAssert = { one: [localAssertAndMissingTableAlternative] } as const
export function tableCallingLocalAssertWithMissingAlternative(key: keyof typeof wrappedLocalAssert) {
  for (const runner of wrappedLocalAssert[key]) runInner(runner)
}

export function cycleInvalidDispatch(run: (command: string) => unknown) { run('checks') }
export function cycleBorrowOwner() { cycleInvalidDispatch(spawnSync) }
export function cycleBorrowingInvalidAssertionDirect() { cycleInvalidDispatch(spawnSync) }
export function cycleBorrowingInvalidAssertionTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) cycleInvalidDispatch(runner)
}

export function cycleValidDispatch(run: (command: string) => unknown) { run('checks') }
export function cycleValidOwner() { cycleValidDispatch(spawnSync) }
export function cycleRetainingValidAssertionDirect() { cycleValidDispatch(spawnSync) }
export function cycleRetainingValidAssertionTable(key: keyof typeof spawnOnly) {
  for (const runner of spawnOnly[key]) cycleValidDispatch(runner)
}
