export const DEFAULT_ID = 42;
export const scalar = () => 1;

export function either(on) {
  if (on) return 2;
  return 3;
}
