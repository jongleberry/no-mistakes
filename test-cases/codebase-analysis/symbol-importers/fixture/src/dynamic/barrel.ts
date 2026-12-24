export async function loadFromBarrel() {
  const { price } = await import('../barrel/outer');
  return price(1);
}
