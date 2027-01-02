declare const incoming: Record<string, string>;
function Implicit({ ink }: { ink?: string }) {
  return <span title={ink} {...arguments[0]} />;
}
export const mark = <Implicit {...incoming} />;
