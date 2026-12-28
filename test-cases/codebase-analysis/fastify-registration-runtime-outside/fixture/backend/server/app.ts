import Fastify from 'fastify'
import load from '@fastify/autoload'
const app = Fastify()
app.get('/hours', hours)
app.register(load, { dir: process.env.ROUTE_DIR })
