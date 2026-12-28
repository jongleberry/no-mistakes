function build() { return async function built(app) { app.get('/built', async () => 'ok') } }
export default build()
