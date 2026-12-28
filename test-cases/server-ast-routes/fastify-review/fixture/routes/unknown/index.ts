export default function plugin(app) { app.get('/unknown', handler) }
export const autoPrefix = process.env.PREFIX
