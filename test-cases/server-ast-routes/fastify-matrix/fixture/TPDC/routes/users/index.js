import makeWrapper from '../../wrap.js'

const wrap = makeWrapper()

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
