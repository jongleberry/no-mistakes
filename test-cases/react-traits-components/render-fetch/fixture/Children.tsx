export function Children() {
  const content = () => fetch("/child");
  return <Container>{content}</Container>;
}
