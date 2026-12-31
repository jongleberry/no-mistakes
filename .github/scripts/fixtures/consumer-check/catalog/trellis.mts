// 🌱
function pick(key) {
  const row = isTall(key)
    ? sql`/* pick */
      SELECT id FROM beds WHERE id = ${key}`
    : sql`/* pick */
      WITH buds AS (SELECT id FROM beds WHERE name = ${key})
      SELECT id FROM buds`
  return query(row)
}

function mixed(key) {
  const row = isTall(key)
    ? shared
    : sql`WITH buds AS (SELECT 1) SELECT * FROM buds`
  return query(row)
}

function chained(key) {
  const row = sql`
    WITH buds AS (SELECT 1) SELECT * FROM buds WHERE id = ${key} AND `.append(filter()).append(tail())
  return query(row)
}

function wrapped(key) {
  const row = sql`
    WITH buds AS (SELECT 1) SELECT * FROM buds WHERE id = ${key} AND `.concat(filter())
  return query(row)
}
