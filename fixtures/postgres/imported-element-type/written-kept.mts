const TABLES = ['alpha_rows', 'skipped_rows'] as const
const kept = TABLES.filter((name): boolean => name !== 'skipped_rows')
kept.push('skipped_rows')
export type Name = (typeof kept)[number]
