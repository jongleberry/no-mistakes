import { Queue, Worker } from 'glide-mq'
const q = new Queue('frames')
const make = ({ queue, name }) => data => queue.add(name, data)
const send = make({ queue: q, name: 'render' })
send({})
new Worker('frames', async job => {
  if (job.name === 'resize') return job.data
})
