import { makeWrapper } from '../../factory.js'

export default makeWrapper()(async app => {
  app.get('/hidden', async () => 'ok')
})
