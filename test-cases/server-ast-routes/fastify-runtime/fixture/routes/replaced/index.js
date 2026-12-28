async function plugin(app) { app.get('/list', handler) }
module.exports = plugin
module.exports.autoPrefix = '/old'
module.exports = async function next(server) { server.get('/new', handler) }
