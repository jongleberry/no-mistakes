import { prepare as create, printer as device, job as task } from './index'
const send = create({ channel: device, task })
export const submit = data => send(data)
