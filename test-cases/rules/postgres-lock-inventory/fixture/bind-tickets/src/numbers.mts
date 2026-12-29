import sql from "sql-template-strings"

function format(value: number): string {
  return `ticket-${value}`
}

export function stamp(value: number): string {
  return format(value)
}

export function lane(value: number): string {
  if (value < 0) return format(0)
  return `room-${value}`
}

export function uncertain(flag) {
  if (flag) return sql`FOR UPDATE`
  return format(8)
}
