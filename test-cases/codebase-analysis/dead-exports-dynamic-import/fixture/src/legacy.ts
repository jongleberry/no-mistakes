// `discount` was removed from price.ts; this load still asks for it.
export async function legacy() {
  const { discount } = await import("./price");
  return discount;
}
