import { enqueue } from '@sample/jobs'
import { BarrelOutbox } from './barrel'
import * as Jobs from './jobs'
import {
  AliasedOutbox,
  AnonJsOutbox,
  BlockedFieldRunOutbox,
  BlockedRunOutbox,
  CleanJsOutbox,
  DelegatedGetterOutbox,
  DirectCtorFieldOutbox,
  DirectCtorMethodOutbox,
  FieldJsOutbox,
  GetterJsOutbox,
  NativeOutbox,
  OpenJsOutbox,
  Outbox,
  PairedReadDelegateOutbox,
  PairedWriteDelegateOutbox,
  PairedWriteHitOutbox,
  SuperDelegateOutbox,
} from './jobs'
import { TsMidOutbox } from './ts-sub'

class JsOutbox extends Outbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 2)
    return ['js']
  }
}

class JsAliasedOutbox extends AliasedOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 3)
    return ['alias']
  }
}

class JsNativeSub extends NativeOutbox {
  items() {
    setTimeout(() => {}, 4)
    return ['native-plain']
  }
  #items() {
    setTimeout(() => {}, 5)
    return ['native-private']
  }
}

class JsGrandChild extends TsMidOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 6)
    return ['grandchild']
  }
}

class JsSuperSub extends SuperDelegateOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 7)
    return ['super']
  }
  run() {
    return super.run()
  }
}

class JsBlockedRunSub extends BlockedRunOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 8)
    return ['blocked']
  }
  run() {
    return Promise.resolve(0)
  }
}

class JsCleanSub extends CleanJsOutbox {
  other() { return ['clean'] }
}

export class JsOpenSub extends OpenJsOutbox {}

class JsGetterSub extends GetterJsOutbox {
  get items() {
    setTimeout(() => {}, 9)
    return () => ['getter']
  }
}

class JsFieldSub extends FieldJsOutbox {
  items = () => ['field']
}

class JsBarrelSub extends BarrelOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 10)
    return ['barrel']
  }
}

class JsNsSub extends Jobs.NsOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 11)
    return ['ns']
  }
}

new JsOutbox().run()
new JsAliasedOutbox().run()
new JsNativeSub().run()
new JsGrandChild().run()
new JsSuperSub().run()
new JsBlockedRunSub().run()
new JsCleanSub().run()
new JsOpenSub().run()
new JsGetterSub().run()
new JsFieldSub().run()
new JsBarrelSub().run()
new JsNsSub().run()
new (class extends AnonJsOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 12)
    return ['anon']
  }
})().run()

class JsBlockedFieldRunSub extends BlockedFieldRunOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 14)
    return ['blocked-field']
  }
  run = () => Promise.resolve(0)
}

class JsDelegatedGetterSub extends DelegatedGetterOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 15)
    return ['delegated-getter']
  }
  get value() {
    return super.value
  }
}

class JsDirectCtorFieldSub extends DirectCtorFieldOutbox {
  items = () => ['ctor-field']
}

class JsDirectCtorMethodSub extends DirectCtorMethodOutbox {
  items() {
    setTimeout(() => {}, 16)
    return ['ctor-method']
  }
}

new JsBlockedFieldRunSub().run()
void new JsDelegatedGetterSub().value
new JsDirectCtorFieldSub()
new JsDirectCtorMethodSub()

class JsPairedReadSub extends PairedReadDelegateOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 17)
    return ['paired-read']
  }
  get value() { return super.value }
  set value(_v) {}
}

class JsPairedWriteSub extends PairedWriteDelegateOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 18)
    return ['paired-write']
  }
  get value() { return Promise.resolve(0) }
  set value(v) { super.value = v }
}

class JsPairedWriteHitSub extends PairedWriteHitOutbox {
  items() {
    enqueue('receipt')
    setTimeout(() => {}, 19)
    return ['paired-write-hit']
  }
  set value(v) { super.value = v }
}

void new JsPairedReadSub().value
new JsPairedWriteSub().value = 1
new JsPairedWriteHitSub().value = 1
