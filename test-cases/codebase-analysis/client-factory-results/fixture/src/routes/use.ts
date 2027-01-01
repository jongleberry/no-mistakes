import { make, build, uncertain, makeStore, editable, legacy, replaced } from "../factories";
import { local, remote, store } from "../results";

make().get("/function");
build().get("/arrow");
uncertain().get("/unknown");
editable.get("/let");
legacy.get("/var");
local.get("/local");
remote.get("/imported");
makeStore().get("x");
store.get("x");
replaced.get("x");
import { unknown } from "../results";
unknown.get("/indirect");
import { makeCaptured } from "../factories";
makeCaptured().get("/captured");
