import Fastify from 'fastify'
import load from '@fastify/autoload'
import path from 'node:path'
const server = Fastify()
server.register(load, { dir: path.join(import.meta.dirname, '../routes') })
