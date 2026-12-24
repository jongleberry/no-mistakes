export async function lazySale() {
  const { discount } = await import('@acme/pricing');
  return discount(1000);
}
