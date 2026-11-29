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

function makeItems(): string[] {
  return Object.assign([], { push: enqueue })
}

const makeArrowItems = (): string[] => Object.assign([], { push: enqueue })
const holder: { items: string[] } = { items: Object.assign([], { push: enqueue }) }

export class FactoryDispatcher {
  fromFunction: string[] = makeItems()
  fromArrow: string[] = makeArrowItems()
  fromMember: string[] = holder.items
  fromLiteral: string[] = ['built-in']
  fromGlobal: string[] = Array.from(['built-in'])

  run() {
    return withTx(async () => {
      this.fromFunction.push('factory')
      this.fromArrow.push('arrow')
      this.fromMember.push('member')
      this.fromLiteral.push('literal')
      this.fromGlobal.push('global')
    })
  }
}
