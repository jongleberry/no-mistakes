const buttonId = "publish";
export default function Page() {
  return (
    <main>
      <button data-testid={buttonId}>Publish</button>
      <button data-testid="save">Save</button>
      <button data-testid="save">Save a copy</button>
    </main>
  );
}
