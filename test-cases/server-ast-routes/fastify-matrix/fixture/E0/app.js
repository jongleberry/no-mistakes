import Fastify from 'fastify'
import plugin from './routes/users/index.js'

const server = Fastify()
server.register(plugin)
export default server
