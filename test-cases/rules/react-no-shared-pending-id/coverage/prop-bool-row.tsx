export function PropBoolRow({
  isAnyBusy,
  isRowBusy,
  onAction,
}: {
  isAnyBusy: boolean;
  isRowBusy: boolean;
  onAction: () => void;
}) {
  return (
    <button type="button" disabled={isAnyBusy || isRowBusy} onClick={onAction}>
      Run
    </button>
  );
}

export function PropBoolRowDirect({
  isRowBusy,
  onAction,
}: {
  isRowBusy: boolean;
  onAction: () => void;
}) {
  return (
    <button type="button" disabled={isRowBusy} onClick={onAction}>
      Direct
    </button>
  );
}
