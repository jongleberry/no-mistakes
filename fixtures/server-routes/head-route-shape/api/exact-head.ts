import { Hono } from 'hono'
const app = new Hono()
app.head('/exact/:id', (c) => c.body(null))
export default app
