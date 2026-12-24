import { ExternalError } from "fixture:runtime"
export class FeatureError extends ExternalError {}
export function report() {
  return describe(new ExternalError())
}
function describe(error: unknown) {
  return String(error)
}
