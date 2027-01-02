import { Hono } from 'hono'
const app = new Hono()
app.head('/review/:id.md', (c) => c.body(null))
export default app
