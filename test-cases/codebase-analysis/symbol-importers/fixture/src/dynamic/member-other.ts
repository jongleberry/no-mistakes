export async function loadMemberTax() {
  return (await import('../price')).tax(1);
}
