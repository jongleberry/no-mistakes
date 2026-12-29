module.exports = async function old(app) { app.get('/before', handler) }
module.exports = async function next(server) { server.get('/after', handler) }
exports.autoload = true
