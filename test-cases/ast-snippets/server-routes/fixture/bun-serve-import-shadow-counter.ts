import * as bunMod from "bun";
import { serve } from "bun";

type FakeServe = (config: unknown) => unknown;
type FakeBun = { serve: FakeServe };
const fakeServe: FakeServe = () => ({});
const fakeBun: FakeBun = { serve: fakeServe };

function paramShadow(serve: FakeServe, bunMod: FakeBun) {
  serve({ routes: { "/api/fake-param-serve": () => new Response("no") } });
  bunMod.serve({ routes: { "/api/fake-param-mod": () => new Response("no") } });
}

{
  const serve = fakeServe;
  const bunMod = fakeBun;
  serve({ routes: { "/api/fake-block-serve": () => new Response("no") } });
  bunMod.serve({ routes: { "/api/fake-block-mod": () => new Response("no") } });
}

serve({ routes: { "/api/real-imported-serve": () => new Response("ok") } });
bunMod.serve({ routes: { "/api/real-imported-mod": () => new Response("ok") } });

export { paramShadow };
