export function build({ channel: destination, task: kind = 'proof' }) {
  return async data => {
    await destination.add(kind, data)
  }
}

import { spool, label } from './values'
export const preset = function ({ device = spool, item = label }) {
  return function (data) {
    return device.add(item, data, { attempts: 2 })
  }
}
export const viaObject = options => data => options.channel.add(options.task, data)
