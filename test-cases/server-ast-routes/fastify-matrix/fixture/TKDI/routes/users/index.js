import wrap from '../../wrap.js'

function validate(req) {
  second(req)
}
function second(req) {
  if (req.get) req.get('/y', async () => 'y')
}

async function plugin(app) {
  app.addHook('onRequest', async (inner) => { validate(inner) })
  app.get('/x', async (inner) => 'x')
}

export default wrap(plugin)
