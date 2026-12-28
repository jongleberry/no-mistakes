import Fastify from 'fastify'
const plugin = getPlugin()
const app = Fastify()
app.get('/hours', hours)
app.register(plugin)
