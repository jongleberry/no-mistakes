export const guards = createGuards();
export const auth = guards.required;
export const fallback = guards.guest;
export function createAuth() {
  return { requireAuth: auth };
}
