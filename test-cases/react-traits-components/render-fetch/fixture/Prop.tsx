export function Prop() {
  return <List renderItem={() => fetch("/prop")} />;
}
