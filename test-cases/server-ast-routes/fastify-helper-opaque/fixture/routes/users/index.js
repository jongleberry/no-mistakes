const identity = value => value
function addRoutes(app) { app.get('/list', async () => 'ok') }
const nested = (router) => router.get('/nested', async () => 'ok')
function delegate(server) { nested(server) }

export default async function (app) {
  addRoutes(identity(app))
  delegate(app)
  app.get('/direct', async () => 'ok')
}
