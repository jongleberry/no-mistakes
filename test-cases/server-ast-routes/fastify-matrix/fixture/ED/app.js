import Fastify from 'fastify'
import plugin from './routes/users/index.js'

const server = Fastify()
server.register(plugin, { prefix: process.env.MOUNT })
export default server
