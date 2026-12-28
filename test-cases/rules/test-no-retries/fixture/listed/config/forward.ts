import { forward } from "../identity";

export function forwarded() {
  return forward({ retries: 4 });
}
