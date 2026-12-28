import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const app = Fastify()
app.register(load, { dir: join(import.meta.dirname, 'plugins'), options: { prefix: process.env.PREFIX } })
export default app
