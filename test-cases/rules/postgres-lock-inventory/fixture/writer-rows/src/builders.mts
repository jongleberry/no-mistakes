import sql from 'sql-template-strings'

export function records() {
  return sql`SELECT id, record_id, upper, user_id AS "userId", options FROM records`
}

export function insertQuery(kind, id) {
  return sql`INSERT INTO activity (kind, record_id) VALUES (${kind}, ${id})`
}

export function pageStatement(kind, recordId, upper) {
  return sql`SELECT id FROM records WHERE kind = ${kind} AND record_id > ${recordId} AND id <= ${upper}`
}

export function findQuery(id) {
  return sql`SELECT id FROM records WHERE user_id = ${id}`
}
