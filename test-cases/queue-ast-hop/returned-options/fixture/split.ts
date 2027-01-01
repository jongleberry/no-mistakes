import { printer } from './index'
const split = options => {
  const { channel: device, task } = options
  return data => device.add(task, data)
}
const submit = split({ channel: printer, task: 'proof' })
submit({})
