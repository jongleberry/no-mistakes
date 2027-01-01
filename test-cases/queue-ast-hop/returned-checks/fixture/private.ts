import { Queue, Worker } from 'glide-mq'
import { refresh } from './maintenance'
const q = new Queue('frames')
const lane = 'blue'
const make = ({ queue, name }) => data => queue.add(name, data, {
  deduplication: { id: 'batch', mode: 'debounce', ttl: 5000 },
  removeOnComplete: false,
  ordering: { key: lane },
})
const send = make({ queue: q, name: 'render' })
send({})
q.add('resize', {}, { ordering: { key: 'green' }, removeOnComplete: true })
new Worker('frames', async job => {
  switch (job.name) {
    case 'render': return refresh()
    case 'resize': return refresh()
  }
})
