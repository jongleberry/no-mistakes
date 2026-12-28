import Fastify from 'fastify'
import plugin from '@local/plugin'
const app = Fastify()
app.get('/hours', hours)
app.register(plugin)
