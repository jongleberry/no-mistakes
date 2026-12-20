const TABLES = ['alpha_rows', 'beta_rows'] as const
type Listed = (typeof TABLES)[number]
export type { Listed as Name }
export type Open = string
export type Union = 'alpha_rows' | 'gamma_rows'
export const LIST = TABLES
export const DECLARED = ['alpha_rows', 'gamma_rows'] as const
