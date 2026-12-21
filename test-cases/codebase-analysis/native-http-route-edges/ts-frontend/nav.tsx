declare function useRouter(): { push(path: string): void };

export function Nav() {
  const router = useRouter();
  router.push('/api/rust-users/42');
  return <a href="/api/dotnet-orders/7">Orders</a>;
}
