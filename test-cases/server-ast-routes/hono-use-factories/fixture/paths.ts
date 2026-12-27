export function users() {
  return "/users";
}
export const dynamic = () => `/users/${Date.now()}`;
export const unknown = function () {
  return globalThis.createMiddleware();
};
export default (function () {
  return `/selected`;
});
