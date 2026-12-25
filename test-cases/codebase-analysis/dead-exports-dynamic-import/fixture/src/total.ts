export async function total() {
  return (await import("./price")).price(1);
}

export async function cost() {
  const { price } = await import("./price");
  return price(2);
}
