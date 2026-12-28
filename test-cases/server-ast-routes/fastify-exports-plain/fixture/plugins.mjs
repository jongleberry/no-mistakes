export default async function standard(app) { app.get('/standard', async () => 'ok') }
export async function admin(app) { app.get('/admin', async () => 'ok') }
export async function staff(app) { app.get('/staff', async () => 'ok') }
export async function star(app) { app.get('/star', async () => 'ok') }
