import { withTransaction, type QueryExecutor } from './types.mts'

// 1. Excused by next-line directive, reached via 2- and 3-caller chains
async function nextLineLoop(query: QueryExecutor, ids: string[]) {
  for (const id of ids) {
    // no-mistakes-disable-next-line query-reached-per-item: sequential per-item update required for lock order
    await query('UPDATE items SET state = $1 WHERE id = $2', ['done', id])
  }
}

async function nextLineHopOne(query: QueryExecutor, ids: string[]) {
  await nextLineLoop(query, ids)
}

export async function nextLineHopTwo(query: QueryExecutor, ids: string[]) {
  await nextLineHopOne(query, ids)
}

export async function nextLineHopThree(query: QueryExecutor, ids: string[]) {
  await nextLineHopTwo(query, ids)
}

// 2. Caller passing executor from a transaction callback (next-line)
export async function nextLineFromTransaction(ids: string[]) {
  return withTransaction(async (query) => {
    await nextLineHopTwo(query, ids)
  })
}

// 3. Excused by same-line directive, reached via 2- and 3-caller chains + transaction callback
async function sameLineLoop(query: QueryExecutor, ids: string[]) {
  for (const id of ids) {
    await query('UPDATE items SET state = $1 WHERE id = $2', ['done', id]) // no-mistakes-disable-line query-reached-per-item: sequential per-item update required for lock order
  }
}

async function sameLineHopOne(query: QueryExecutor, ids: string[]) {
  await sameLineLoop(query, ids)
}

export async function sameLineHopTwo(query: QueryExecutor, ids: string[]) {
  await sameLineHopOne(query, ids)
}

export async function sameLineHopThree(query: QueryExecutor, ids: string[]) {
  await sameLineHopTwo(query, ids)
}

export async function sameLineFromTransaction(ids: string[]) {
  return withTransaction(async (query) => {
    await sameLineHopTwo(query, ids)
  })
}

// 4. Control: caller that itself loops over the excused helper (must report)
export async function outerLoopControl(query: QueryExecutor, groups: string[][]) {
  for (const group of groups) {
    await nextLineLoop(query, group)
  }
}

// 5. Control: chain with no directive (must report once, at the loop)
async function undirectedLoop(query: QueryExecutor, ids: string[]) {
  for (const id of ids) {
    await query('UPDATE items SET state = $1 WHERE id = $2', ['pending', id])
  }
}

async function undirectedHopOne(query: QueryExecutor, ids: string[]) {
  await undirectedLoop(query, ids)
}

export async function undirectedHopTwo(query: QueryExecutor, ids: string[]) {
  await undirectedHopOne(query, ids)
}

export async function undirectedHopThree(query: QueryExecutor, ids: string[]) {
  await undirectedHopTwo(query, ids)
}
