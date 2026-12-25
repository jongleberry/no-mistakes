const WRITTEN = { save: "satisfies-written", other: "satisfies-other" };
(WRITTEN satisfies Record<string, string>).save = "other";

const READ_ONLY = { save: "satisfies-kept" };

function rowId(flag?: boolean) {
  return flag ? "row-maybe" : undefined;
}

export function ShadowedList({ id = "shadowed-row", ids }: { id?: string; ids: string[] }) {
  return <ul>{ids.map((id) => <li key={id} data-testid={id}>Shadowed</li>)}</ul>;
}

export function KeptList({ id = "kept-row", ids }: { id?: string; ids: string[] }) {
  return <ul>{ids.map((item) => <li key={item} data-testid={id}>Kept</li>)}</ul>;
}

export default function Page({ flag }: { flag?: boolean }) {
  return (
    <main>
      <button data-testid={WRITTEN.save}>Written</button>
      <button data-testid={READ_ONLY.save}>Kept</button>
      <span data-testid={rowId(flag)}>Maybe</span>
    </main>
  );
}
