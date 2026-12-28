import child from './child.js'
import other from './other.js'
import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const app = Fastify()
app.register(load, { dir: join(import.meta.dirname, 'routes') })
app.register(other, { prefix: '/static' })

async function local(app) {
  app.get('/hidden', async () => 'ok')
  app.register(child, { prefix: '/child' })
}
app.register(local, { prefix: process.env.PREFIX })
export default app
