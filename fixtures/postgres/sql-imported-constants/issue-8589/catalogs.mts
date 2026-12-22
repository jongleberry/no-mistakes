declare const extra: Record<string, { table: string; column: string }>
declare function row(): { table: string; column: string }
export const aliased = { cat: row(), dog: row() } as const
export const renamed = { cat: { table: 'cats', column: 'cat_id' } } as const
export const forwarded = { cat: { table: 'cats', column: 'cat_id' }, dog: { table: 'dogs', column: 'dog_id' } } as const
export let reassigned = { cat: { table: 'cats', column: 'cat_id' } } as const
export const widened = { cat: { table: 'cats', column: 'cat_id' } }
export const spread = { cat: { table: 'cats', column: 'cat_id' }, ...extra } as const
