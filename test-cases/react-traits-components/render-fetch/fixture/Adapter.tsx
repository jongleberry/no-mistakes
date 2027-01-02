export function Adapter({ adapter }) {
  adapter.map(() => fetch("/adapter"));
  return <div />;
}
