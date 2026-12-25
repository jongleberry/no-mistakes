import axios from "axios";
import { redirect, useRouter } from "next/navigation";

const router = useRouter();

export function catchParameter() {
  try {
    run();
  } catch (router) {
    router.push("/ignored-catch");
  }
  try {
    run();
  } catch ({ redirect, axios }) {
    redirect("/ignored-catch-redirect");
    axios({ url: "/ignored-catch-axios" });
  }
}

export function loopHeads(items) {
  for (const router of items) router.push("/ignored-for-of");
  for (const redirect in items) redirect("/ignored-for-in");
  for (let router = items; router; ) {
    router.push("/ignored-for");
  }
}

export const functionName = function redirect() {
  redirect("/ignored-function-name");
};

export const className = class redirect {
  method() {
    redirect("/ignored-class-name");
  }
};

export function switchScope(kind) {
  switch (kind) {
    case "a":
      const router = local;
      break;
    case "b":
      router.push("/ignored-switch");
  }
}

export class StaticBlock {
  static {
    const redirect = local;
    redirect("/ignored-static-block");
  }
}

namespace Inner {
  const redirect = local;
  redirect("/ignored-namespace");
}

export const arrow = (router) => () => router?.push("/ignored-arrow");

export function scopesEnd() {
  router.push("/after-scopes");
  redirect("/after-scopes-redirect");
  axios({ url: "/after-scopes-axios" });
}
