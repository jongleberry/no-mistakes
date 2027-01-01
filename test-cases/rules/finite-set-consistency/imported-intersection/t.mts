import type { Other } from './other.mts'
type Three = Other & { status: 'a' | 'b' }
type Four = { id: string } & { status: 'a' | 'b' }
export const LIST = ['a','b'] as const
import type { Plain, Child, Merged, Narrow, Index, Mapped, Generic, Conditional, Computed, LocalAlias, Inherited, Renamed as OtherName } from './shapes.mts'
import type { Plain as ViaBarrel } from './barrel.mts'
import type { Absent } from './missing.mts'
type WithPlain = { status: 'a' | 'b' } & Plain
type WithChild = { status: 'a' | 'b' } & Child
type WithMerged = { status: 'a' | 'b' } & Merged
type WithNarrow = { status: 'a' | 'b' } & Narrow
type WithIndex = { status: 'a' | 'b' } & Index
type WithMapped = { status: 'a' | 'b' } & Mapped
type WithGeneric = { status: 'a' | 'b' } & Generic<number>
type WithConditional = { status: 'a' | 'b' } & Conditional
type WithComputed = { status: 'a' | 'b' } & Computed
type WithLocalAlias = { status: 'a' | 'b' } & LocalAlias
type WithInherited = { status: 'a' | 'b' } & Inherited
type WithOtherName = { status: 'a' | 'b' } & OtherName
type WithViaBarrel = { status: 'a' | 'b' } & ViaBarrel
type WithAbsent = { status: 'a' | 'b' } & Absent
type WithDrift = { status: 'a' | 'c' } & Other
type WithWithout = { id: 'a' | 'b' } & Plain
import type { Model, State, Hidden, Cycle, Method, Invalid } from './shapes.mts'
import type { Hidden as HiddenClass } from './barrel.mts'
type WithModel = Model & { status: 'a' | 'b' }
type WithState = State & { status: 'a' | 'b' }
type WithHidden = Hidden & { status: 'a' | 'b' }
type WithCycle = Cycle & { status: 'a' | 'b' }
type WithMethod = Method & { status: 'a' | 'b' }
type WithInvalid = Invalid & { status: 'a' | 'b' }
type WithHiddenClass = HiddenClass & { status: 'a' | 'b' }
type Unproven = Child & {
  status: 'a' | 'b'
}
// no-mistakes-disable-next-line finite-set-consistency
type Suppressed = Child & {
  status: 'a' | 'b'
}
type MissingStatus = Child & { id: string }
type Status = 'a' | 'b'
type LocalError = Plain & {
  status: Status
}
// no-mistakes-disable-next-line finite-set-consistency
type SuppressedLocalError = Plain & {
  status: Status
}
type Nested = {
  a: Child & {
    status: 'a' | 'b'
  }
}
type SuppressedNested = {
  // no-mistakes-disable-next-line finite-set-consistency
  a: Child & {
    status: 'a' | 'b'
  }
}
type ArrayItem = {
  items: (Child & {
    status: 'a' | 'b'
  })[]
}
type SuppressedArrayItem = {
  // no-mistakes-disable-next-line finite-set-consistency
  items: (Child & {
    status: 'a' | 'b'
  })[]
}
type FirstImport = {
  a: Plain & {
    b: Child & {
      status: 'a' | 'b'
    }
  }
}
type SuppressedFirstImport = {
  // no-mistakes-disable-next-line finite-set-consistency
  a: Plain & {
    b: Child & {
      status: 'a' | 'b'
    }
  }
}
type BeforeImport = {
  status?: 'a' | 'b'
} & Child
type SuppressedBeforeImport = {
  // no-mistakes-disable-next-line finite-set-consistency
  status?: 'a' | 'b'
} & Child
type VariantImport =
  | (Child & { kind: 'issue', status: 'a' | 'b' })
  | { kind: 'other', status: 'a' | 'b' }
// no-mistakes-disable-next-line finite-set-consistency
type SuppressedVariantImport =
  | (Child & { kind: 'issue', status: 'a' | 'b' })
  | { kind: 'other', status: 'a' | 'b' }
