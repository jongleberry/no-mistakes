import makeWrapper from '../../wrap.js'

const wrap = makeWrapper()

function validate(req) {
  return req
}

async function plugin(app) {
  app.addHook('onRequest', async (app) => { validate(app) })
  app.get('/x', async (app) => 'x')
}

export default wrap(plugin)
