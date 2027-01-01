import { api } from "../http";
import { remote, cache, maybe, make, makeCache } from "../barrel";
import outside from "../../shared/client";
import other from "../../shared/cache";
import { api as alias } from "@/http";
import { cache as unrelated } from "@/http";
import { client, store } from "@sample/http";
export function GET() {
  api.get("/");
  remote.get("/");
  maybe.get("/");
  make().get("/");
  const instance = make();
  instance.post("/");
  outside.get("/");
  alias.get("/");
  client.get("/");
  cache.get("/");
  other.get("/");
  unrelated.get("/");
  store.get("/");
  makeCache().get("/");
}
export function read(api: Map<string, string>) { return api.get("/"); }
import { api as dictionary, make as otherMaker } from "@/unrelated";
import { library, local } from "../barrel";
dictionary.get("/");
local.get("/");
otherMaker({ create: () => new Map() }).get("/");
library.create().get("/");
import { api as ambiguous } from "../ambiguous";
ambiguous.get("/");
