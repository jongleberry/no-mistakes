import * as bun from "bun";
import { serve } from "bun";

serve({
  routes: {
    "/api/metrics": () => new Response("metrics"),
  },
});

bun.serve({
  routes: {
    "/api/ping": () => new Response("pong"),
  },
});
