export abstract class FactoryOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class ArrowFactoryOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class PassthroughOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class MixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class NamedMixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class ChainedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class BoundOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class CrossBoundOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class AnonOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class AnonExprOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class MixinOwnOverrideOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class OpenFactoryOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class NamespaceOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class RegistryOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class DefaultParamOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class BranchAOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class BranchBOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class CoalesceOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class SharedAOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class SharedBOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class BlockedMixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class IgnoredArgOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class OpaqueMixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class RecursiveMixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class DerivedSubOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export class OtherBase {
  run() { return [] }
}

export abstract class CoalesceSuppliedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class DefaultSuppliedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class ReassignedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export function withMixinOwnedRun<T extends new (...args: any[]) => object>(Base: T) {
  return class MixinOwned extends Base {
    private items() { return ['mixin-owned'] }
    run() { return this.items() }
  }
}

export abstract class CoalesceOmittedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class CoalesceUndefinedOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class BareReturnOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class NestedNamedMixinOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class SpreadCoalesceOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}

export abstract class ReassignedParamOutbox {
  private items() { return ['base'] }
  run() { return this.items() }
}
