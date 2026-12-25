function Header() {
  fetch("/api/header");
  return <h1>header</h1>;
}

export default function Page() {
  return <Header />;
}
