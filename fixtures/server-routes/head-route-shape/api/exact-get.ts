import { Hono } from 'hono'
const app = new Hono()
app.get('/exact/:id', (c) => c.text('ok'))
export default app
