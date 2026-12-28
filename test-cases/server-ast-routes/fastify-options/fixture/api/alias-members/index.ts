import fp from 'fastify-plugin'
async function plugin(server) {
  server.get('/members', listMembers)
}
const wrapped = fp(plugin, { encapsulate: true })
wrapped.autoPrefix = '/people'
export default wrapped
