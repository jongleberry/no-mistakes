export async function plugin(app) {
  app.get('/named', async () => 'named')
}
