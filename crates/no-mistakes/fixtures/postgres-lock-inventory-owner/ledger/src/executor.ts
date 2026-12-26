import { beginTransaction, write, type TransactionQuery } from "@example/db"
async function run(q: TransactionQuery) { await q('SELECT 1') }

export async function selectRunner(flag: boolean) {
  await using tx = await beginTransaction()
  await run(flag ? write : tx)
}
export async function transform(after?: (tx: TransactionQuery) => TransactionQuery) {
  await using tx = await beginTransaction()
  const q = after?.(tx) ?? tx
  await run(q)
}
export async function dispatch(input: {execute(tx: TransactionQuery): Promise<void>}) {
  await using tx = await beginTransaction()
  await input.execute(tx)
  await tx('SELECT id FROM lanterns FOR UPDATE')
}
export async function remember() {
  let held: TransactionQuery | undefined
  await using tx = await beginTransaction()
  held = tx
  await tx('SELECT id FROM lanterns FOR UPDATE')
  return held === tx
}

export async function escaped(send: Function) {
  let other
  await using tx = await beginTransaction()
  other = tx
  send(other)
}
