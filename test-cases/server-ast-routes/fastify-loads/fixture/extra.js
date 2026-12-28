const outside = require('./routes/harbor/outside')
export default async function extra(app) { app.register(outside) }
