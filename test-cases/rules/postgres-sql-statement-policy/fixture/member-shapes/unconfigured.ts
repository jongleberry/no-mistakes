import { begin } from '@example/other'
await using tx = await begin()
tx.client.query('TRUNCATE unconfigured')
