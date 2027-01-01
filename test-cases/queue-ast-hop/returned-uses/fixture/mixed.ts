import { q } from './construct'
const make = ({ queue, name }) => data => queue.add(name, data)
const send = make({ queue: q, name: 'poster' })
send({})
items.map(send)
