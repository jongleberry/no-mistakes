import Router from '@koa/router'

const router = new Router()
function addBirds(router) {
  router.prefix('/v1')
  router.get('/birds', async ctx => { ctx.body = 'birds' })
}
addBirds(router)
