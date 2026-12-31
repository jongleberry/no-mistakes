import * as ns from "../http";
import { net } from "../index";
import { network } from "../public";
export function read(key: string) {
  ns.http.get("/x");
  net.http.get("/y");
  network.http.get("/z");
  ns.store.get("x");
  ns[key].get("/dynamic");
}
export function shadow(ns: any) {
  ns.http.get("/local");
  const net = ns;
  net.http.get("/local");
}
import { connections } from "../relay";
connections["http"].get("/static");
net.store.get("x");
import * as all from "../public";
all.services.net.http.get("/nested");
all.services.net.store.get("x");
