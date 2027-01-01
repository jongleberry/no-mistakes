export function Unknown() {
  useCustom(() => fetch("/unknown"));
  return <div />;
}
export function Parent() { return <Unknown />; }
