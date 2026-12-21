import { columns } from './write.mts'
import { it } from 'vitest'
it.each(columns)('boat', row => { row.key = 'lost_at' })
