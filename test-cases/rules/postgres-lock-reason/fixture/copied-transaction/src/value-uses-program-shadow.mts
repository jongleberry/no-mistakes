// Program-level lexical shadowing and hoisted ESM import.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { unknownHelper } from '@app/opaque'

export async function programClassShadowTwin() {
  await using query = await beginTransaction()
  const store = new Map()
  store.get(query)
}

class Map {
  get(tx: TransactionQuery) {
    return unknownHelper(tx)
  }
}

export async function hoistedImportCleanTwin() {
  await using query = await beginTransaction()
  assert(query, 500, 'needs a transaction')
  await query.query('SELECT 1')
}

import assert from 'http-assert'
