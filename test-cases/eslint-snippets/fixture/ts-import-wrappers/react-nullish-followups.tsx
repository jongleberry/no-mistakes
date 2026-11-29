import type { ReactNode as Slot } from "react";
import type * as R from "react";

const Named = class Slot {
  render(value: Slot) {
    return value ?? null;
  }
};

const key = "child";
interface Computed {
  [key]: Slot;
}
export const computed = (props: Computed) => props.child ?? null;

function wrapper() {
  function R() {}
  return (value: R.ReactNode) => value ?? null;
}

switch (true) {
  case probe((props: CaseProps) => props.child ?? null):
    type CaseProps = { child: Slot };
    break;
}

export const forward = (source: { child: Slot }) => child ?? null;
const source = { child: "" };
const { child } = source;

type Box<T> = { child: T };
interface Derived extends Box<Slot> {}
export const inherited = (props: Derived) => props.child ?? null;
export const intersection = (props: Derived & { label: string }) => props.child ?? null;
export const conflict = (props: Derived & { child: string }) => props.child ?? null;

type Text = string;
type Fixed<T> = { child: Text };
type Shadowed<Text> = Fixed<number>;
export const shadowed = (props: Shadowed<Slot>) => props.child ?? null;

type Forward<U> = Box<U>;
export const chained = (props: Forward<Slot>) => props.child ?? null;

interface GenericDerived<U> extends Box<U> {}
export const instantiated = (props: GenericDerived<Slot>) => props.child ?? null;
export const scalar = (props: GenericDerived<string>) => props.child ?? null;

namespace MergedQualifier {
  function R() {}
  namespace R {
    export type ReactNode = string;
  }
  export const render = (value: R.ReactNode) => value ?? null;
}

interface UnionDerived<U> extends Box<U | null> {}
export const inheritedUnion = (props: UnionDerived<Slot>) => props.child ?? null;
export const inheritedScalarUnion = (props: UnionDerived<string>) => props.child ?? null;
export const computedRead = (props: Computed) => props[key] ?? null;
