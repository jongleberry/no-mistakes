import { begin } from '@example/db'
await using tx = await begin()
tx.client.query('TRUNCATE imported')
