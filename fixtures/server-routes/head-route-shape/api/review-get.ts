import { Hono } from 'hono'
const app = new Hono()
app.get('/review/:id', (c) => c.text('ok'))
export default app
