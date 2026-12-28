import crew = require('./routes/harbor/crew')
import './routes/harbor/side'
export default async function more(app) { app.register(crew) }
