type Refusal = "denied" | "blocked";
export type Status = Refusal | "pending";

export type ForwardStatus = ForwardRefusal | "pending";
type ForwardRefusal = "denied" | "blocked";

type Base = "denied";
type Mid = Base | "blocked";
export type MultiHop = (Mid) | "pending";

type Shared = "denied";
type Left = Shared | "blocked";
type Right = Shared | "pending";
export type Diamond = Left | Right;

type NullableRefusal = "denied" | "blocked" | null;
export type StringStatus = NullableRefusal | "pending";
