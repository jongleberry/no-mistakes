export default async function wrapped(app) { app.get('/wrapped', async () => 'ok') }
