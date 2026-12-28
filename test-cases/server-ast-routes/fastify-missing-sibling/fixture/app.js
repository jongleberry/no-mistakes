import missing from './missing.js'
import other from './other.js'
import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const app = Fastify()
app.register(load, { dir: join(import.meta.dirname, 'routes') })
app.register(other, { prefix: '/static' })
app.register(missing)
export default app
