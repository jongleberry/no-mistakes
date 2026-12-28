import makeWrapper from '../../wrap.js'

const wrap = makeWrapper()

function validate(req) {
  return req
}

async function plugin(app) {
  validate(app)
  app.get('/x', async (inner) => 'x')
}

export default wrap(plugin)
