async function plugin(app) { app.get('/enabled', handler) }
plugin.autoPrefix += '/more'
plugin.autoload = true
export default plugin
