export function Caller() {
  fetch("/api/twice");
  fetch("/api/twice");
  return <div />;
}
