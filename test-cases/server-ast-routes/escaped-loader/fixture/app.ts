import Fastify from 'fastify'
import { boot } from './loader'
import { join } from 'node:path'

const app = Fastify()
app.register(boot, { dir: join(import.meta.dirname, 'routes') })
