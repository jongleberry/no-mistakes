import { TABLES } from '@fixture/conditional-sql'

const widened = TABLES as unknown as string[]
widened.push('delta_rows')
