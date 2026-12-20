import { TABLES } from '@fixture/conditional-sql-control'

const widened = TABLES as unknown as string[]
widened.push('delta_rows')
