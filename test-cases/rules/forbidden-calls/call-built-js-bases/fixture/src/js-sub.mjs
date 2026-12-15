import { opaqueMixin } from '@external/mixins'
import * as Bases from './bases'
import {
  AnonExprOutbox,
  AnonOutbox,
  BareReturnOutbox,
  BlockedMixinOutbox,
  BoundOutbox,
  BranchAOutbox,
  BranchBOutbox,
  ChainedOutbox,
  CoalesceOmittedOutbox,
  CoalesceOutbox,
  CoalesceSuppliedOutbox,
  CoalesceUndefinedOutbox,
  DefaultParamOutbox,
  DefaultSuppliedOutbox,
  DerivedSubOutbox,
  FactoryOutbox,
  IgnoredArgOutbox,
  MixinOutbox,
  MixinOwnOverrideOutbox,
  NamedMixinOutbox,
  NestedNamedMixinOutbox,
  OpaqueMixinOutbox,
  OtherBase,
  PassthroughOutbox,
  ReassignedOutbox,
  ReassignedParamOutbox,
  RecursiveMixinOutbox,
  RegistryOutbox,
  SharedAOutbox,
  SharedBOutbox,
  SpreadCoalesceOutbox,
  withMixinOwnedRun,
} from './bases'
import * as Mixins from './mixins.mjs'
import { aliasedMixin, ExportedBuilt, makeArrowBase, makeOpenBase } from './mixins.mjs'

function makeBase() {
  return FactoryOutbox
}

function makeAnonBase() {
  return AnonExprOutbox
}

function passthrough(Base) {
  return Base
}

function withLogging(Base, flag = true) {
  return flag ? class extends Base {
    log() { return 'logged' }
  } : Base
}

function withNamedClass(Base) {
  class Mixed extends Base {
    tag() { return 'named' }
  }
  return Mixed
}

const withOuter = (Base) => class extends Base {
  outer() { return 1 }
}

const withInner = (Base) => class extends Base {
  inner() { return 2 }
}

function withOverride(Base) {
  return class extends Base {
    items() {
      setTimeout(() => {}, 11)
      return ['mixin-own']
    }
  }
}

function withDefault(Base = DefaultParamOutbox) {
  return class extends Base {}
}

function pickBase(flag) {
  return flag ? BranchAOutbox : BranchBOutbox
}

function coalesceBase(candidate) {
  return candidate ?? CoalesceOutbox
}

function coalesceSupplied(candidate) {
  return candidate ?? CoalesceSuppliedOutbox
}

function withDefaultSupplied(Base = DefaultSuppliedOutbox) {
  return class extends Base {}
}

function withBlockedRun(Base) {
  return class extends Base {
    run() { return [] }
  }
}

function ignoreBase(_Base) {
  return OtherBase
}

function loopMixin(Base) {
  return loopMixin(Base)
}

class JsFactorySub extends makeBase() {
  items() {
    setTimeout(() => {}, 1)
    return ['factory']
  }
}

const arrowAlias = makeArrowBase
class JsArrowSub extends arrowAlias() {
  items() {
    setTimeout(() => {}, 2)
    return ['arrow']
  }
}

class JsPassthroughSub extends passthrough(PassthroughOutbox) {
  items() {
    setTimeout(() => {}, 3)
    return ['passthrough']
  }
}

class JsMixinSub extends withLogging(MixinOutbox) {
  items() {
    setTimeout(() => {}, 4)
    return ['mixin']
  }
}

class JsNamedMixinSub extends withNamedClass(NamedMixinOutbox) {
  items() {
    setTimeout(() => {}, 5)
    return ['named-mixin']
  }
}

class JsChainedSub extends withOuter(withInner(ChainedOutbox)) {
  items() {
    setTimeout(() => {}, 6)
    return ['chained']
  }
}

const Built = withLogging(BoundOutbox)
class JsBoundSub extends Built {
  items() {
    setTimeout(() => {}, 7)
    return ['bound']
  }
}

class JsCrossBoundSub extends ExportedBuilt {
  items() {
    setTimeout(() => {}, 8)
    return ['cross-bound']
  }
}

new (class extends withLogging(AnonOutbox) {
  items() {
    setTimeout(() => {}, 9)
    return ['anon']
  }
})().run()

export const AnonExprSub = class extends makeAnonBase() {
  items() {
    setTimeout(() => {}, 10)
    return ['anon-expr']
  }
}

class JsInheritMixinSub extends withOverride(MixinOwnOverrideOutbox) {}

export class JsOpenFactorySub extends makeOpenBase() {}

class JsNsSub extends aliasedMixin(Mixins.withNsLogging(Bases.NamespaceOutbox)) {
  items() {
    setTimeout(() => {}, 12)
    return ['ns']
  }
}

const registry = { nested: { Base: RegistryOutbox } }
const wrappers = { wrap: withLogging }
class JsRegistrySub extends wrappers.wrap(registry.nested.Base) {
  items() {
    setTimeout(() => {}, 13)
    return ['registry']
  }
}

class JsIifeSub extends ((Base) => class extends Base {})(DerivedSubOutbox) {
  extra() { return 0 }
}

class JsDefaultParamSub extends withDefault() {
  items() {
    setTimeout(() => {}, 14)
    return ['default-param']
  }
}

class JsBranchSub extends pickBase(true) {
  items() {
    setTimeout(() => {}, 15)
    return ['branch']
  }
}

class JsCoalesceSub extends coalesceBase(null) {
  items() {
    setTimeout(() => {}, 16)
    return ['coalesce']
  }
}

class JsSharedASub extends withLogging(SharedAOutbox) {
  items() {
    setTimeout(() => {}, 17)
    return ['shared-a']
  }
}

class JsSharedBSub extends withLogging(SharedBOutbox) {}

class JsBlockedSub extends withBlockedRun(BlockedMixinOutbox) {
  items() {
    setTimeout(() => {}, 18)
    return ['blocked']
  }
}

class JsIgnoredSub extends ignoreBase(IgnoredArgOutbox) {
  items() {
    setTimeout(() => {}, 19)
    return ['ignored']
  }
}

class JsOpaqueSub extends opaqueMixin(OpaqueMixinOutbox) {
  items() {
    setTimeout(() => {}, 20)
    return ['opaque']
  }
}

class JsLoopSub extends loopMixin(RecursiveMixinOutbox) {
  items() {
    setTimeout(() => {}, 21)
    return ['loop']
  }
}

class JsMidDynamic extends withLogging(DerivedSubOutbox) {}
class JsLeafStatic extends JsMidDynamic {
  items() {
    setTimeout(() => {}, 22)
    return ['derived-leaf']
  }
}

class JsCoalesceSuppliedSub extends coalesceSupplied(OtherBase) {
  items() {
    setTimeout(() => {}, 23)
    return ['coalesce-supplied']
  }
}

class JsDefaultSuppliedSub extends withDefaultSupplied(Error) {
  items() {
    setTimeout(() => {}, 24)
    return ['default-supplied']
  }
}

let ReassignedBase = withLogging(ReassignedOutbox)
ReassignedBase = OtherBase
class JsReassignedSub extends ReassignedBase {
  items() {
    setTimeout(() => {}, 25)
    return ['reassigned']
  }
}

class JsMixinOwnedSub extends withMixinOwnedRun(OtherBase) {
  items() {
    setTimeout(() => {}, 26)
    return ['mixin-owned-sub']
  }
}

function coalesceOmitted(Base) {
  return Base ?? CoalesceOmittedOutbox
}
class JsCoalesceOmittedSub extends coalesceOmitted() {
  items() {
    setTimeout(() => {}, 27)
    return ['coalesce-omitted']
  }
}

function coalesceUndefined(Base) {
  return Base ?? CoalesceUndefinedOutbox
}
class JsCoalesceUndefinedSub extends coalesceUndefined(undefined) {
  items() {
    setTimeout(() => {}, 28)
    return ['coalesce-undefined']
  }
}

function bareReturnBase() {
  return
}
class JsBareReturnSub extends (bareReturnBase() ?? BareReturnOutbox) {
  items() {
    setTimeout(() => {}, 29)
    return ['bare-return']
  }
}

function withNestedNamed(Base) {
  class Inner extends Base {}
  class Outer extends Inner {}
  return Outer
}
class JsNestedNamedSub extends withNestedNamed(NestedNamedMixinOutbox) {
  items() {
    setTimeout(() => {}, 30)
    return ['nested-named']
  }
}

function chooseSpread(_opts, Base) {
  return Base ?? SpreadCoalesceOutbox
}
class JsSpreadCoalesceSub extends chooseSpread(...[{}, OtherBase]) {
  items() {
    setTimeout(() => {}, 31)
    return ['spread-coalesce']
  }
}

function chooseReassigned(Base, override) {
  if (override) Base = override
  return Base ?? ReassignedParamOutbox
}
class JsReassignedParamSub extends chooseReassigned(undefined, OtherBase) {
  items() {
    setTimeout(() => {}, 32)
    return ['reassigned-param']
  }
}

new JsFactorySub().run()
new JsArrowSub().run()
new JsPassthroughSub().run()
new JsMixinSub().run()
new JsNamedMixinSub().run()
new JsChainedSub().run()
new JsBoundSub().run()
new JsCrossBoundSub().run()
new AnonExprSub().run()
new JsInheritMixinSub().run()
new JsOpenFactorySub().run()
new JsNsSub().run()
new JsRegistrySub().run()
new JsDefaultParamSub().run()
new JsBranchSub().run()
new JsCoalesceSub().run()
new JsSharedASub().run()
new JsSharedBSub().run()
new JsBlockedSub().run()
new JsIgnoredSub().run()
new JsOpaqueSub().run()
new JsLoopSub().run()
new JsLeafStatic().run()
new JsCoalesceSuppliedSub().run()
new JsDefaultSuppliedSub().run()
new JsReassignedSub().run()
new JsMixinOwnedSub().run()
new JsCoalesceOmittedSub().run()
new JsCoalesceUndefinedSub().run()
new JsBareReturnSub().run()
new JsNestedNamedSub().run()
new JsSpreadCoalesceSub().run()
new JsReassignedParamSub().run()
