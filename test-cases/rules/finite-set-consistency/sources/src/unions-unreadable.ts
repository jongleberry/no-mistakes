import type { ExternalUnion } from "./shared";

type OpenRefusal = "denied" | string;
type NullableRefusal = "denied" | null;
type CycleA = CycleB | "denied";
type CycleB = CycleA | "blocked";
type GenericRefusal<T> = T | "denied";
declare namespace Ns {
  export type Item = "denied";
}

export type WithImported = ExternalUnion | "pending";
export type WithOpen = OpenRefusal | "pending";
export type WithNullable = NullableRefusal | "pending";
export type WithCycle = CycleA | "pending";
export type WithGeneric = GenericRefusal<"blocked"> | "pending";
export type WithQualified = Ns.Item | "pending";
