const sub = async app => {
  app.get('/detail', async () => 'detail')
}
const hidden = async app => {
  app.get('/hidden', async () => 'hidden')
}

export default async function users(app) {
  app.get('/list', async () => 'list')
  app.register(sub, { prefix: '/sub' })
  app.register(hidden, { prefix: process.env.PREFIX })
}
