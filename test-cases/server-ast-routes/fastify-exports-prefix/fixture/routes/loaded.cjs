module.exports = async function loaded(app) { app.get('/loaded', async () => 'ok') }
