import { grove as fruit } from "./catalog";
import { loop } from "./loop";

export const app = mergeRouters(
  router({ health: procedure.query(() => true) }),
  router({ market: { fruit }, loop }),
);
