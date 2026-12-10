import assert from 'node:assert/strict'

export async function scenario() {
  assert.equal(Number(process.env.ACTUAL), 42)
}
