function Header() {
  return <h1>header</h1>;
}

function Unused() {
  fetch("/api/unused");
  return <p>unused</p>;
}

function Slot() {
  fetch("/api/slot");
  return <p>slot</p>;
}

function Frame({ Slot }) {
  return <Slot />;
}

export default function Page({ icon }) {
  document.createElement("div");
  return (
    <Frame Slot={icon}>
      <Header />
    </Frame>
  );
}
