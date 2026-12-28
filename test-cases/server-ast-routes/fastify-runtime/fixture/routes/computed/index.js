async function plugin(app) { app.get('/list', handler) }
export default plugin
plugin[process.env.KEY] = false
