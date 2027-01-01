import { Queue, Worker } from 'glide-mq'
const q = new Queue('paper')
const make = ({ queue, name }) => data => queue.add(name, data, { priority: 1 })
const send = make({ queue: q, name: 'fold' })
send({})
q.add('cut', {}, { attempts: 3 })
new Worker('paper', async job => job.data)
