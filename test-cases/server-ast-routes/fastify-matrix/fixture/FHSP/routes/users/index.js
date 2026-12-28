import wrap from 'fastify-plugin'

function validate(req) {
  return req
}

async function plugin(app) {
  app.get('/x', async (app) => { validate(app); return 'x' })
}

export default wrap(plugin)
