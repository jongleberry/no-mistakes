import { grove as fruit } from "./catalog";
import { loop } from "./loop";

export const app = mergeRouters(
  router({ health: procedure.query(() => true) }),
  router({ market: { fruit }, loop }),
);

export function makeRouter() {
  return router({ user: { get: procedure.query(h) } });
}
export const makeArrow = () => router({ user: { list: procedure.query(h) } });
export const makeOther = () => notARouter({ user: { skip: procedure.query(h) } });

const selected = fruit;
export const outer = router({ outer: selected });
function nested() {
  const selected = other;
  return router({ inner: selected });
}
