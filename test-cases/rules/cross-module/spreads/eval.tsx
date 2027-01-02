declare const unknownBag: object;
function Indirect({ tone }: { tone?: string }) {
  const bag = eval("arguments[0]");
  return <i title={tone} {...bag} />;
}
export const indirect = <Indirect {...unknownBag} />;
