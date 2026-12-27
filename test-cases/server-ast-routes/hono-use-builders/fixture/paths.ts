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
export function overloaded(): string;
export function overloaded(value: string): string;
export function overloaded(value?: string) {
  return "/exported";
}
const FIXED = "/fixed" as const;
const CHECKED = "/checked" satisfies string;
const DYNAMIC = `/users/${globalThis.tenant}`;
export const fixed = () => FIXED;
export const checked = () => CHECKED;
export const dynamic = () => DYNAMIC;
declare module "hono" {
  interface ContextVariableMap {
    tenant: string;
  }
}
export const afterModule = () => BASE;
export default function defaultPath() {
  return "/stale";
}
defaultPath = () => "/changed";
export const selfHandler = function BASE() {
  return BASE;
};
function makeHandler() {
  return function BASE() {
    return BASE;
  };
}
export const nestedHandler = makeHandler();
const handlerFactory = function BASE() {
  return () => BASE;
};
export const outerHandler = handlerFactory();
export const otherPath = function BASE() {
  return FIXED;
};
export const passHandler = (BASE: unknown) => BASE;
