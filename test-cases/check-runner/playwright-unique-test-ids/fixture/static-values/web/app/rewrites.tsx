// A write that always runs starts again from itself. Each string has a literal
// twin below: an element that can get it repeats it, any other does not.
const TICK = `tick-value`;
const PAIR = { save: "pair-save", remove: "pair-remove" };
const ROW = "row-constant";
function rowId(name: string) {
  return ROW;
}

export function Rewrites({ props }: { props: any }) {
  let late;
  late = props.id;
  if (!late) late = "late-fallback";
  let other = "other-kept";
  other = other || props.id;
  let drafted = "draft-dropped";
  drafted = "draft-final";
  let suffixed = "suffix-old";
  suffixed = suffixed + "-x";
  let ids = { save: "object-dropped" };
  ids = { save: "object-final" };
  let getId;
  getId = props.getId;
  if (!getId) getId = () => "getter-fallback";
  return (
    <form>
      <button data-testid={late} />
      <button data-testid={other} />
      <button data-testid={drafted} />
      <button data-testid={suffixed} />
      <button data-testid={ids.save} />
      <button data-testid={getId()} />
      <button data-testid={TICK} />
      <button data-testid={PAIR?.["save"]} />
      <button data-testid={rowId(props.name)} />
    </form>
  );
}

export function Twins() {
  return (
    <form>
      <button data-testid="late-fallback" />
      <button data-testid="other-kept" />
      <button data-testid="draft-final" />
      <button data-testid="draft-dropped" />
      <button data-testid="suffix-old" />
      <button data-testid="object-final" />
      <button data-testid="object-dropped" />
      <button data-testid="getter-fallback" />
      <button data-testid="tick-value" />
      <button data-testid="pair-save" />
      <button data-testid="pair-remove" />
      <button data-testid="row-constant" />
    </form>
  );
}

// `render` can be called before the second write, so the first string may be seen.
export function Hoisted() {
  let id = "hoisted-early";
  const first = render();
  id = "hoisted-late";
  return [first, render()];
  function render() {
    return <button data-testid={id} />;
  }
}

export function HoistedTwins() {
  return (
    <form>
      <button data-testid="hoisted-early" />
      <button data-testid="hoisted-late" />
    </form>
  );
}
