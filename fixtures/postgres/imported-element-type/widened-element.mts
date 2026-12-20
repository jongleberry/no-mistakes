export const TABLES = ['alpha_rows' as string] as const
export type Name = (typeof TABLES)[number]
