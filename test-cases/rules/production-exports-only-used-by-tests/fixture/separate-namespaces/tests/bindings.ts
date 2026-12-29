import type { Label } from "../src/types";
function Label(value: Label) { return value.title; }
Label({ title: "hello" });
