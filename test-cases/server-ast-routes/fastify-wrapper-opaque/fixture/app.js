import { named } from './named.js'
import { wrap } from './barrel.js'
import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const app = Fastify()
app.register(load, { dir: join(import.meta.dirname, 'routes') })

async function local(router) {
  router.get('/local', async () => 'ok')
}

app.register(named, { prefix: '/named-prefix' })
app.register(wrap(local), { prefix: '/local-prefix' })
export default app
