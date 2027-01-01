export function CustomEvent() {
  return <List onRenderItem={() => fetch("/item")} />;
}
