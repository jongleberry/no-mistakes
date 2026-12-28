import autoload from '@fastify/autoload'
import { join } from 'node:path'
export default function start(app) {
  app.register(autoload, { dir: join(__dirname, 'routes'), options: opts })
}
