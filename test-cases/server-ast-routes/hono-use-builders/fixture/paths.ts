export function pickGrove() {
  return "/grove";
}
export function pickDock() {
  return "/dock";
}
pickDock = () => "/pier";
export const pickCove = () => `/cove/${Date.now()}`;
export const checkPass = () => async (_, next) => next();
const BASE = "/users";
export function fromBase() {
  return BASE;
}
function makeBuilder() {
  return () => "/factory";
}
export const fromFactory = makeBuilder();
makePath = () => "/new";
export function makePath() {
  return "/old";
}
export const unknown = globalThis.configureMiddleware();
export function shifted() {
  return BASE;
}
shifted = () => "/moved";
function tenantBuilder() {
  return function () {
    return `/tenants/${globalThis.tenant}`;
  };
}
export const tenantPath = tenantBuilder();
