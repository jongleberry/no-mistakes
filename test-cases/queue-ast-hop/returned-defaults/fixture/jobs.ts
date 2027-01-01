import { Queue, Worker } from 'glide-mq'
const q = new Queue('stock', { defaultJobOptions: { attempts: 2 } })
const other = new Queue('index')
const settings = { attempts: 1 }
const make = ({ queue, name }) => data => queue.add(name, data, { removeOnComplete: true })
const bounded = ({ queue, name }) => data => queue.add(name, data, { ...settings })
const open = ({ queue, name }) => data => queue.add(name, data, { ...options() })
make({ queue: q, name: 'store' })({})
bounded({ queue: other, name: 'save' })({})
open({ queue: other, name: 'load' })({})
new Worker('stock', async job => job.data)
new Worker('index', async job => job.data)
