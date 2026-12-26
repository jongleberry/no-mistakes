export default function* streamLedger() {
  yield fetch("/api/stream");
}

export function StreamPanel() {
  streamLedger();
  return <section />;
}
