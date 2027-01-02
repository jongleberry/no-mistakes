import { query } from '@example/db'
import { select } from './guards.mjs'

query(select({ page: true }))
query(select())
