import { format as render } from "../src/format.mjs"
render(1)
export const load = () => import("../src/format.mjs")
export type Namespace = typeof import("../src/format.mjs")
