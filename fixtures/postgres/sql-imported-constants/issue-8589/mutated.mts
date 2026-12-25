export const mutated = { cat: { table: 'cats', column: 'cat_id' } } as const
;(mutated.cat as { table: string }).table = 'eels'
