import type { Label } from "../src/types";
function Label(value: Label) { return value.title; }
Label({ title: "hello" });
type Result = ReturnType<typeof Label>;
type FunctionName = typeof Label.name;
declare function make<T>(): T;
type Factory = typeof make<Label>;
