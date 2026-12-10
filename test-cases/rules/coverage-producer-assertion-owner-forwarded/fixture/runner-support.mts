export async function runStep(name: string, fn: () => Promise<void>) {
  try {
    await fn()
  } catch (err) {
    throw new Error(name, { cause: err })
  }
}
