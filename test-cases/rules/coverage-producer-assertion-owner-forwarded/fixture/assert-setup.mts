function noop() {}
function invoke(callback: () => void) { callback() }
const table = { unowned: [noop] } as const

export function dispatch(key: keyof typeof table) {
  for (const runner of table[key]) invoke(runner)
}

export function assertSetup(result = dispatch('unowned')) { return result }
