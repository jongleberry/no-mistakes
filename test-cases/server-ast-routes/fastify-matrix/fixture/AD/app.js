import Fastify from 'fastify'
import load from '@fastify/autoload'
import { join } from 'node:path'

const server = Fastify()
server.register(load, { dir: join(import.meta.dirname, 'routes'), options: { prefix: process.env.MOUNT } })
export default server
