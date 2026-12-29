import sql from "sql-template-strings"

const duration = 8

export function schedule(token: string, start: Date = new Date()) {
  return sql`SELECT ${token}, ${start}, ${duration}, ${start}`
}

export function arrange(chair, room, people, extras) {
  return sql`SELECT ${chair}, ${room}, ${people}, ${extras}`
}
