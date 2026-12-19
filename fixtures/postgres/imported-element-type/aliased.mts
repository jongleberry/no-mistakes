const SOURCE = ['alpha_rows', 'skipped_rows'] as const
;(SOURCE as unknown as string[]).push('delta_rows')

export { SOURCE as TABLES }
