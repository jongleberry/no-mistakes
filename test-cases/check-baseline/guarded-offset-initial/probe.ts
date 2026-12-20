import { query } from '@db/psql'
query('SELECT old.id FROM placeholder_table old WHERE old.placeholder_column = $1::uuid ORDER BY old.id LIMIT 10 OFFSET 1')
