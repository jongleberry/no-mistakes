async function sub(app) {
  app.get('/detail', async () => 'detail')
}

export default async function users(app) {
  app.get('/list', async () => 'list')
  app.register(sub, { prefix: '/sub' })
}
