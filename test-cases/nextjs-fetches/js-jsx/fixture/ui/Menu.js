export async function Menu() {
  const response = await fetch("/api/menu");
  return <nav>{response.status}</nav>;
}
