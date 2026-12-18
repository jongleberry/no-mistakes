import { Pool } from '@example/db/setup'
import { type Pool as Admin, type QueryExecutor, withTransactionForTest, makeBegin } from '@example/db'
const pool = new Pool({})
;(await pool.connect()).query('TRUNCATE connected')
function clean(admin: Admin) { admin.query('TRUNCATE admin') }
function run(input: { query: QueryExecutor }) { input.query<number>('TRUNCATE inline') }
withTransactionForTest(async query => { query.client.query('TRUNCATE contextual') })
const begin = makeBegin({})
await using setup = await begin()
setup.client.query('TRUNCATE resource')
function missing(input: { client: any }) { input.client.query('TRUNCATE untyped') }
