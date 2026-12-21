import { columns } from './write.mts'
import { it as check } from 'vitest'
check.each(columns)('boat', name => console.log(name))
