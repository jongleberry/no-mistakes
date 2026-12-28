import wrap from '../../wrap.js'

function validate(req) {
  second(req)
}
function second(req) {
  if (req.get) req.get('/y', async () => 'y')
}

async function plugin(app) {
  validate(app)
  app.get('/x', async (inner) => 'x')
}

export default wrap(plugin)
