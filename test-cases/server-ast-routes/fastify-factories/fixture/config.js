import Fastify from 'fastify'

const other = Fastify()
other.get('/independent', async () => 'ok')
export default { other }
