import { wrap } from './barrel.js'

export const named = wrap(async router => {
  router.get('/named', async () => 'ok')
})
