import { q } from './construct'
const make = ({ queue, name }) => data => queue.add(name, data)
const m = { send: make({ queue: q, name: 'tile' }) }
m.send({})
