import { enqueue } from '@sample/jobs'
import { withTx } from './tx'

class ConciseArrowEscape {
  items: string[] = []
  sort = () => this.items.sort()

  run() {
    const alias = this.sort()
    alias.push = (value: string) => {
      enqueue(value)
      return 1
    }
    return withTx(async () => {
      this.items.push('escaped')
    })
  }
}

class DiscardedArrowResult {
  items: string[] = []
  sort = () => {
    this.items.sort()
  }

  run() {
    this.sort()
    return withTx(async () => {
      this.items.push('discarded')
    })
  }
}
