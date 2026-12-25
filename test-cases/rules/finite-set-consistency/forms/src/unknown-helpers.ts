import { defineRoutes } from "./shared";

const EXTRA = [{ open: 1 }] as const;
function withDefaults(routes: Record<string, number>) {
  routes.archived = 3;
  return routes;
}
async function loadRoutes(routes: Record<string, number>) {
  return routes;
}
const second = (_first: object, routes: object) => routes;

export const IMPORTED = defineRoutes({ open: 1, closed: 2 });
export const CHANGED = withDefaults({ open: 1, closed: 2 });
export const PROMISED = loadRoutes({ open: 1, closed: 2 });
export const SPREAD_ARGUMENT = second(...EXTRA, { open: 1, closed: 2 });
export const TOO_FEW = second({ open: 1, closed: 2 });
export function scoped() {
  const second = (routes: object) => Object.keys(routes);
  const LOCAL_HELPER = second({ open: 1, closed: 2 });
  return LOCAL_HELPER;
}
