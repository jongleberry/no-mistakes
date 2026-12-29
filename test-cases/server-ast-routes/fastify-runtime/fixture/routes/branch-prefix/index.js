async function plugin(app) { app.get('/item', handler) }
plugin.autoPrefix += '/more'
if (condition) plugin.autoPrefix = '/maybe'
export default plugin
