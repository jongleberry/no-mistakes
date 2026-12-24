import sql, { type SQLStatement } from 'sql-template-strings'

// Helpers that only join. What they return is a value unless it is read as text.
export function csv(parts: string[]): string {
  return parts.join(',')
}

export function words({ parts }: { parts: string[] }): string {
  return parts.join(' ')
}

// The joined text is dropped, so it cannot change the statement.
export function afterCsv(parts: string[]): SQLStatement {
  csv(parts)
  return sql`SELECT id FROM widgets`
}

export function afterWords(parts: string[]): SQLStatement {
  words({ parts })
  return sql`SELECT id FROM widgets FOR UPDATE`
}

// This one is also given a statement, so an unread call may have changed it.
export function filteredAfterCsv(filter: SQLStatement, parts: string[]): SQLStatement {
  csv(parts)
  return sql`SELECT id FROM widgets WHERE `.append(filter)
}
