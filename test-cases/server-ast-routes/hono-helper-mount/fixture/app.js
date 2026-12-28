import { Hono } from 'hono'

const app = new Hono()
const router = new Hono()
const h = c => c.text('ok')
function addBirds(router) {
  router.get('/birds', h)
  router.on('POST', '/eggs', h)
}
addBirds(router)
app.route('/api', router).get('/health', h)
