import { query } from '@example/db'
import sql from 'sql-template-strings'
import { documented as renamed, bare } from '../sql/fragments.mjs'

query(sql`SELECT id FROM refunds`.append(renamed))
query(sql`SELECT id FROM refunds`.append(bare))
