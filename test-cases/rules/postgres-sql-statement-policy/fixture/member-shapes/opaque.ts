import { beginAny } from '@example/db'
await using tx = await beginAny()
tx.client.query('TRUNCATE opaque')
