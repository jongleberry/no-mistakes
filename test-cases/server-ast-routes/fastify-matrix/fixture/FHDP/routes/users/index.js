import wrap from 'fastify-plugin'

function validate(req) {
  return req
}

async function plugin(app) {
  app.get('/x', async (inner) => { validate(inner); return 'x' })
}

export default wrap(plugin)
