import { q } from './construct'
const make = ({ queue, name }) => data => queue.add(name, data)
let send = make({ queue: q, name: 'tile' })
send({})
