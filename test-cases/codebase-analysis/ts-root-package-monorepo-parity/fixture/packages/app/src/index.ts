import { rootHelper } from "#root";
import { rootHelper as selfRoot } from "mono-root/root";

export function appFn(): string {
  return `${rootHelper()}-${selfRoot()}`;
}
