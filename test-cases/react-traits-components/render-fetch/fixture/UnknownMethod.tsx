export function UnknownMethod({ adapter }) {
  adapter.handleSubmit(() => fetch("/custom"));
  return <div />;
}
