// `render` can be called before the write, so the first string still counts.
export function Hoisted({ next }: { next: string }) {
  let id = "hoisted-first";
  const first = render();
  id = next;
  return [first, render()];
  function render() {
    return <div data-testid={id} />;
  }
}
