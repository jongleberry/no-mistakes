import { scenario } from './scenario.mts'
import { runStep } from './runner-support.mts'

const ordinary = [scenario] as const
const domains = { ordinary, capacity: [scenario] } as const
const mixed = { ordinary, capacity: [unowned] } as const

export async function dynamic(name: keyof typeof domains) {
  for (const runner of domains[name]) await runStep(runner.name, runner)
}

export async function forwarded() {
  await runStep(scenario.name, scenario)
}

export async function direct() {
  await scenario()
}

export async function unowned() {
  await Promise.resolve()
}

export async function mixedTable(name: keyof typeof mixed) {
  for (const runner of mixed[name]) await runStep(runner.name, runner)
}

export async function unknown(fn: () => Promise<void>) {
  await runStep(fn.name, fn)
}
