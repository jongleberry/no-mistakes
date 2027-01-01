export function UnknownThen({ adapter }) {
  adapter.then(() => fetch("/custom"));
  return <div />;
}
