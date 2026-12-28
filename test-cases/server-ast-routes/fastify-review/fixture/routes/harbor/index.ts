import boats from './boats'
import load from '@fastify/autoload'
import { join } from 'node:path'
export default async function harbor(fastify) {
  const app = fastify.withTypeProvider()
  app.get('/alias', handler)
  fastify.register(async (child) => {
    child.get('/boats', handler)
    child.register(load, { dir: join(__dirname, '../../extra') })
  }, { prefix: '/inner' })
  app.register(boats)
}
