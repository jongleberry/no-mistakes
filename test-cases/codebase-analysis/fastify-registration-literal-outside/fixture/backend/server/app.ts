import Fastify from 'fastify'
import load from '@fastify/autoload'
import path from 'node:path'
const app = Fastify()
app.get('/hours', hours)
app.register(load, { dir: path.join(import.meta.dirname, '../routes') })
