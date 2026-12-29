// 🌱
function count() {
  const seed = sql`/* tally */
    SELECT count(*) FROM beds`
  seed.append(filter())
  return query(seed)
}

function list() {
  return query(build())
}

function build() {
  const rows = sql`
    SELECT id FROM beds`
  rows.append(filter())
  return rows
}

const unrelated = sql`SELECT 1`
