export function Options() {
  useThing({ load: () => fetch("/options") });
  return <div />;
}
