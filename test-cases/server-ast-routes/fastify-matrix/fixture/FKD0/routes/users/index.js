function validate(req) {
  return req
}

async function plugin(app) {
  app.addHook('onRequest', async (inner) => { validate(inner) })
  app.get('/x', async (inner) => 'x')
}

export default plugin
