async function plugin(app) { app.get('/key', handler) }
plugin[process.env.KEY] = '/runtime'
plugin.autoload = true
export default plugin
