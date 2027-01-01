import { Fault as Problem } from "./target"
import * as api from "./target"

export function fail(args: [string]) {
  new Problem(...args)
  new api.Fault("bad")
}

export function unrelated(Problem: typeof Error) {
  new Problem("other")
}
