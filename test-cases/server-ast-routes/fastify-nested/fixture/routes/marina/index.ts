import load from '@fastify/autoload'
import { join } from 'node:path'
export default async function marina(app) {
  app.register(load, { dir: join(__dirname, '..', '..', 'fees') })
}
export const autoPrefix = '/billing'
