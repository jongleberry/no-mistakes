export function Loader() {
  fetch("/api/loader");
  return <p>loader</p>;
}

export default function Fallback() {
  fetch("/api/fallback");
  return <p>fallback</p>;
}
