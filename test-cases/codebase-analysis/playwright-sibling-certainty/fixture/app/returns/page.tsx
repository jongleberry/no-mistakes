export default async function Returns() {
  await fetch("/api/returns");
  return <main data-testid="returns">Returns</main>;
}
