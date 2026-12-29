async function plugin(app) { app.get('/item', handler) }
module.exports = plugin
module.exports.autoPrefix = '/attached-prefix'
