async function plugin(app) { app.get('/stable', handler) }
plugin.autoPrefix += '/unknown'
plugin.autoPrefix = '/known'
export default plugin
