function Other() {
  return <p>other</p>;
}

function Header() {
  fetch("/api/private-header");
  return <h1>header</h1>;
}

export { Other as Header };

export default function Page() {
  return <Header />;
}
