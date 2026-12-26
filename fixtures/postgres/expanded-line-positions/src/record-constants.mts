// Imported const records for testing pinned entries.
export const QUERIES = {
  paged: '\n\n\nOFFSET 5',
  pagedAlt: '\n\n\nOFFSET 10',
} as const

export const QUIET_QUERIES = {
  first: '\n\n\nORDER BY id',
  second: '\n\n\nLIMIT 5',
} as const
