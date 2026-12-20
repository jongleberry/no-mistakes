export const TABLES = ['alpha_rows', 'beta_rows', 'gamma_rows', 'skipped_rows'] as const

;(TABLES as unknown as string[]).push('delta_rows')
