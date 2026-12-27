export default function plugin(app) { app.get('/config', handler) }
export function autoConfig() { return { prefix: process.env.PREFIX } }
