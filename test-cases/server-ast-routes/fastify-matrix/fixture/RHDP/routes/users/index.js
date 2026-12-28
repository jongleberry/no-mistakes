import wrap from 'fastify-plugin'

function validate(req) {
  if (req.get) req.get('/y', async () => 'y')
}

async function plugin(app) {
  app.get('/x', async (inner) => { validate(inner); return 'x' })
}

export default wrap(plugin)
