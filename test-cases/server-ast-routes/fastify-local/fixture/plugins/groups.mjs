const detail = async app => {
  app.get('/info', async () => 'info')
}

async function group(app) {
  app.register(detail, { prefix: '/nested' })
}

export default async function groups(app) {
  app.register(group, { prefix: '/first' })
  app.register(group, { prefix: '/second' })
}
