export default function Layout() {
  fetch("/api/layout");
  return <main />;
}

export function Preview() {
  return <Layout />;
}
