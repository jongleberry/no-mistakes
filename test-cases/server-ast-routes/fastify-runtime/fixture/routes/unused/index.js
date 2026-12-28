function unused(app) { app.get('/dead', handler) }
export default async function alive(app) { app.get('/live', handler) }
