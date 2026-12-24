// No executor type on `query`, so no check reads this SQL where it is written.
export async function bumpUntyped(id, query) {
  await query('UPDATE jobs SET tries = tries + 1 WHERE id = $1', [id])
}

export async function lockUntyped(id, query) {
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}
