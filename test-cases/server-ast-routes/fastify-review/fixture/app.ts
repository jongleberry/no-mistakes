import load from '@fastify/autoload'
import path from 'node:path'
export default function start(app) {
  app.get('/hours', hours)
  app.register(load, {dir: path.join(import.meta.dirname, 'routes')})
}
