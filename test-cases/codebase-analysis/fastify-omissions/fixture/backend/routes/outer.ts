import autoload from '@fastify/autoload'
import { join } from 'node:path'
export const autoPrefix = runtimePrefix
export default async function outer(app) {
  app.register(autoload, { dir: join(__dirname, '../nested') })
}
