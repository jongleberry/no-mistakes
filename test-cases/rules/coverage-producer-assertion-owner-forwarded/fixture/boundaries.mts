import { scenario } from './scenario.mts'
import { runStep } from './runner-support.mts'
import { unowned } from './runner.mts'

const shared = [scenario] as const
const privateTable = { ordinary: shared } as const
export const exposedTable = { ordinary: shared } as const

const mutable = { ordinary: [scenario] }
const conditional = { ordinary: [scenario] } as const

export async function exposedAlias(name: keyof typeof privateTable) {
  for (const runner of privateTable[name]) await runStep(runner.name, runner)
}

export async function mutableTable(name: keyof typeof mutable) {
  for (const runner of mutable[name]) await runStep(runner.name, runner)
}

export async function conditionalDispatch(name: keyof typeof conditional, enabled: boolean) {
  for (const runner of conditional[name]) {
    if (enabled) await runStep(runner.name, runner)
  }
}

export async function unownedArgument() {
  await runStep(unowned.name, unowned)
}

declare const externalRunner: () => Promise<void>
const opaque = { ordinary: [scenario], external: [externalRunner] } as const

export async function opaqueMember(name: keyof typeof opaque) {
  for (const runner of opaque[name]) await runStep(runner.name, runner)
}

export async function twoCalls() {
  await runStep(unowned.name, unowned)
  await runStep(scenario.name, scenario)
}
