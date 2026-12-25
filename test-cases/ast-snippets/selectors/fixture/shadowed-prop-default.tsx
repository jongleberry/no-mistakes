export function ShadowedList({ id = "shadowed-row", ids }: { id?: string; ids: string[] }) {
  return (
    <ul>
      {ids.map((id) => (
        <li key={id} data-testid={id}>
          Shadowed item
        </li>
      ))}
    </ul>
  );
}

export function ShadowedDestructured({ id = "shadowed-row", ids }: { id?: string; ids: { id: string }[] }) {
  return (
    <ul>
      {ids.map(({ id }) => (
        <li key={id} data-testid={id}>
          Destructured item
        </li>
      ))}
    </ul>
  );
}

export function ShadowedFnExpr({ id = "shadowed-row", ids }: { id?: string; ids: string[] }) {
  return (
    <ul>
      {ids.map(function (id) {
        return (
          <li key={id} data-testid={id}>
            FnExpr item
          </li>
        );
      })}
    </ul>
  );
}

export function KeptList({ id = "kept-row", ids }: { id?: string; ids: string[] }) {
  return (
    <ul>
      {ids.map((item) => (
        <li key={item} data-testid={id}>
          Kept item
        </li>
      ))}
    </ul>
  );
}
