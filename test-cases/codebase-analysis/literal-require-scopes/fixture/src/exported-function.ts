export function checkout(items: { cents: number }[]): number {
  return require("./price").total(items);
}
