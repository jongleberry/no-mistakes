import { withTx } from './tx'
import { enqueue } from '@sample/jobs'

export class Dispatcher {
  items: string[] = Object.assign([], { push: enqueue })

  run() {
    return withTx(async () => {
      this.items.push('ready')
    })
  }
}
