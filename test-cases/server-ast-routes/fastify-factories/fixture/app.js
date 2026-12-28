import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'
import config from './config.js'
import { makePlugin, makeRoutes } from './factory.js'

const server = Fastify()
async function routes(app) {
  app.register(makeRoutes(config), { prefix: '/bad' })
  app.register(makePlugin())
  app.register(load, { dir: join(import.meta.dirname, 'routes') })
}
server.register(routes)
