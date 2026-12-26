export default function loadLedger() {
  return fetch("/api/ledger");
}

export function LedgerPanel() {
  loadLedger();
  return <section />;
}

export function ShadowedLedger({ loadLedger }: { loadLedger: () => void }) {
  loadLedger();
  return <section />;
}

export function DeferredLedger() {
  return <button onClick={() => loadLedger()} />;
}
