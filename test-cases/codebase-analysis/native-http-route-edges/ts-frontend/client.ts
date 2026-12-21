export async function callNativeRoutes(id: string) {
  await fetch('/api/rust-users/42');
  await fetch('/api/rocket-items/5');
  await fetch('/api/dotnet-orders/7');
  await fetch('/api/swift-items/9');
  await fetch('/api/rust-users/' + id);
}
