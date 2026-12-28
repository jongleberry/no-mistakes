export default function plugin(app) { app.get('/computed', handler) }
plugin['autoPrefix'] = process.env.PREFIX
