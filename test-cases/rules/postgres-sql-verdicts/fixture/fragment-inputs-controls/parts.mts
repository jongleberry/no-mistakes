import sql from 'sql-template-strings'

export const aliased = sql` OFFSET 1`
export const optional = sql` OFFSET 2`
export const branch = sql` OFFSET 3`
export const mutable = sql` OFFSET 4`
export const shadow = sql` OFFSET 5`
export const changed = sql` OFFSET 6`
export const other = sql` OFFSET 7`
export const shared = sql` OFFSET 8`
export const nested = sql` OFFSET 9`
export const guarded = sql` OFFSET 10`
export const edited = sql` OFFSET 11`
edited.append(' FOR SHARE')

export const key = sql`id`
export const source = sql` FROM books`
