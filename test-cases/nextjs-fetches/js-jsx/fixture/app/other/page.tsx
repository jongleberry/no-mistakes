export default async function Other() {
  const response = await fetch("/api/other");
  return <p>{response.status}</p>;
}
