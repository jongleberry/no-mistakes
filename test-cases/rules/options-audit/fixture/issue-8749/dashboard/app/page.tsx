export default async function Dashboard() {
  const response = await fetch("/api/orders");
  return <p>{response.status}</p>;
}
