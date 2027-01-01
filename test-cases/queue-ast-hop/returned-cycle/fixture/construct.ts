import { Queue } from 'glide-mq'
const a = new Queue('draft')
const b = new Queue('proof')
const make = ({ queue, name }) => data => queue.add(name, data)
export const draft = make({ queue: a, name: 'write' })
export const proof = make({ queue: b, name: 'read' })
