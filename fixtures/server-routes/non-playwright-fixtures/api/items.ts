import { Hono } from 'hono'
const app = new Hono()
app.get('/api/items', (c) => c.json([]))
export default app
