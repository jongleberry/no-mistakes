export const TaxButton = ({ show }: { show(rate: number): void }) => (
  <button onClick={() => import("./tax.json").then(({ rate }) => show(rate))}>Tax</button>
);
