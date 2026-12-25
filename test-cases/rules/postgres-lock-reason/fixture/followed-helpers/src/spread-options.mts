// Spreads in the options written at the call of the library's `transaction`.
import { beginTransaction, transaction, type TransactionQuery } from '@app/db'

type Options = { query?: TransactionQuery }

async function spread(options: Options) {
  await transaction({ ...options }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function twoSpreads(defaults: Options, options: Options) {
  await transaction({ ...defaults, ...options }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function spreadAfter(defaults: Options, query: TransactionQuery) {
  await transaction({ query, ...defaults }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

export async function spreadCall() {
  await using query = await beginTransaction()
  await spread({ query })
}

export async function twoSpreadsCall() {
  await using query = await beginTransaction()
  await twoSpreads({}, { query })
}

export async function spreadAfterCall() {
  await using query = await beginTransaction()
  await spreadAfter({ query }, query)
}
