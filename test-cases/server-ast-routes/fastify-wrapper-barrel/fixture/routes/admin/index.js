import fp from '../../wrapper.js'

export default fp(async app => {
  app.get('/list', async () => 'ok')
}, { encapsulate: true })
