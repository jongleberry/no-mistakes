module.exports = async app => { app.get('/runtime', handler) }
module.exports['autoPrefix'] = process.env.PREFIX
