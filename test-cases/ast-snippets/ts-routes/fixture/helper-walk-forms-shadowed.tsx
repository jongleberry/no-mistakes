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

function path() {
  return "/admin";
}

const site = () => "/site";

export function localDeclarations(items) {
  redirect(path());
  redirect(site());
  {
    const path = () => "/public";
    let site = items.site;
    redirect(path());
    redirect(site());
  }
  redirect(path());
  redirect(site());
}

export function localFunction() {
  redirect(path());
  function path() {
    return "/public";
  }
}

export function localClassAndPattern(items) {
  if (items) {
    class path {}
    const { site } = items;
    redirect(path());
    redirect(site());
  }
  for (const path of items) redirect(path());
  redirect(path());
  redirect(site());
}

export function localVar(items) {
  if (items) {
    var site = items.site;
  }
  redirect(site());
}

export function afterLocalVar() {
  redirect(site());
}

const adminPath = path;

export function aliasBesideLocal() {
  const path = "/public";
  redirect(adminPath());
}

export function aliasBesideParameter(path) {
  redirect(adminPath());
}
