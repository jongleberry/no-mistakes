import { query } from '@example/db'
import sql from 'sql-template-strings'
import { columns } from './fields.mjs'

query(sql`SELECT `.append(columns('x')).append(' FROM items x OFFSET 1'))
query(sql`SELECT `.append(columns()).append(' FROM items'))
