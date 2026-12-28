import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const server = Fastify()
async function routes(app) {
  app.register(async function (inner) {
    inner.register(load, { dir: join(import.meta.dirname, 'routes') })
  }, { prefix: '/v1' })
}
server.register(routes)
export default server
