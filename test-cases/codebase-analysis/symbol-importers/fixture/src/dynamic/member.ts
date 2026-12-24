export async function loadMember() {
  return (await import('../price')).price(1);
}
