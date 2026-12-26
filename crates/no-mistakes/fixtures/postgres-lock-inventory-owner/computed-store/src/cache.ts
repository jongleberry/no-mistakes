import { beginTransaction } from "@example/db"
import assert from "node:assert"

function reserve(q) {
  q("SELECT id FROM parcels FOR SHARE")
  return "parcel"
}

function update(q, cache) {
  assert(cache[reserve(q)] = true)
}

export async function deliver(cache) {
  await using tx = await beginTransaction()
  update(tx, cache)
}
