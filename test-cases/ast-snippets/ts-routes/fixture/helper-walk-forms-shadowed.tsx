import { redirect } from "next/navigation";
import { userPath as to } from "./paths";
import * as paths from "./paths";

export function catchParameter() {
  try {
    run();
  } catch (to) {
    redirect(to());
  }
  try {
    run();
  } catch ({ paths }) {
    redirect(paths.user());
  }
}

export function loopHeads(items) {
  for (const to of items) redirect(to());
  for (const paths in items) redirect(paths.user());
  for (let to = items; to; ) {
    redirect(to());
  }
}

export const functionName = function to() {
  redirect(to());
};

export const className = class to {
  method() {
    redirect(to());
  }
};

export function switchScope(kind) {
  switch (kind) {
    case "a":
      const to = local;
      break;
    case "b":
      redirect(to());
  }
}

export class StaticBlock {
  static {
    const paths = local;
    redirect(paths.user());
  }
}

namespace Inner {
  const to = local;
  redirect(to());
}

export const arrow = (to) => () => ({ href: to() });

export function scopesEnd() {
  redirect(to());
}
