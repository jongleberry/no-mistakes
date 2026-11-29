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

const overridden: string[] = Object.assign([], { push: enqueue })

export class AliasedDispatcher {
  items: string[] = overridden

  run() {
    return withTx(async () => {
      this.items.push('aliased')
    })
  }
}
