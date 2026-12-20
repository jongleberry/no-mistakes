async function load(flag) {
  await first(flag ? "a" : "b");
  await second();
}

import { requireAdmin as gate, getTranslations } from "./auth";
import { requireAdmin } from "./other";
import * as auth from "./auth";

async function protectedRead(params, route) {
  await gate();
  await read();
  const key = await params;
  await read();
  let user;
  user = await auth.requireAdmin();
  await read();
  await route.searchParams;
  await read();
}

async function independent() {
  await getTranslations();
  await read();
  await gate();
  await requireAdmin();
  await read();
}

async function shadowed(gate) {
  await gate();
  await read();
}
