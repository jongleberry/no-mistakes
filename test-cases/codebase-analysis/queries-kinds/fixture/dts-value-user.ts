// `Foo` is only a type, so TypeScript removes this import from its output.
import { Foo } from "./types";

export const f: Foo = { x: 1 };
