export function Mocked() {
  return <p>Named only in the vi.mock factory</p>;
}

export function Unused() {
  return <p>Taken from import() and never used</p>;
}

export function Dialog() {
  return <dialog>Shares its name with a component of @vendor/ui</dialog>;
}
