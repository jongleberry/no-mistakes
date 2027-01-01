import { Queue } from 'glide-mq'
const q = new Queue('gallery')
const sender = ({ queue, name }) => data => queue.add(name, data)
const send = sender({ queue: q, name: 'frame' })
await send({})
function fallback({ queue = q, name = 'mat' }) {
  return data => queue.add(name, data)
}
const mount = fallback({})
mount({})
