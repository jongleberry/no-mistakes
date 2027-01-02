export function AdapterFind({ adapter }) {
  adapter.find(() => fetch("/adapter"));
  return <div />;
}
