export const TABLES = ['alpha_rows', 'beta_rows'] as const
;(TABLES as unknown as string[]).push('delta_rows')
export type Name = (typeof TABLES)[number]
