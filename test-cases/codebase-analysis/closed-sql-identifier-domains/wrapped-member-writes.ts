const allowed = ["alpha", "beta"];
const named = ["alpha", "beta"];
const unchanged = ["alpha", "beta"];

export function replace(name: string) {
  (allowed[0] as string) = name;
  (named.length!) = 1;
  return allowed.includes(name) && unchanged.includes(name);
}
