export async function run() {
  const { shade } = await import('./source')
  const tint = { amount: 2 }
  return shade(tint.amount)
}

export async function renamed() {
  const { shade: tint } = await import('./source')
  function shadow(tint: (x: number) => number) {
    return tint(4)
  }
  return tint(2)
}

export async function namespace() {
  const mod = await import('./source')
  return mod.shade(1)
}

export function unrelated() {
  const shade = (x: number) => x
  return shade(3)
}

export async function computed(path: string) {
  const { shade } = await import(path)
  return shade(5)
}
