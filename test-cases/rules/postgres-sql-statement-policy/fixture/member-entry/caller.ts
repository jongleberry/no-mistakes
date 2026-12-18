import { type Logger, DisposablePool, makeSync, type Client } from '@example/db'
function log(logger: Logger) { logger.query('TRUNCATE log_only') }
using pool = new DisposablePool()
;(await pool.connect()).query('TRUNCATE disposable')
declare class LocalPool { connect(): Promise<Client> }
;(await new LocalPool().connect()).query('TRUNCATE local')
const begin = makeSync()
const client = await begin()
client.query('TRUNCATE synchronous')
