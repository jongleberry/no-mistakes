export async function callRustUsersPost(api: { delete: (p: string) => Promise<void> }) {
  await fetch('/api/rust-users/42', { method: 'POST' });
  await api.delete('/api/rust-users/42');
}
