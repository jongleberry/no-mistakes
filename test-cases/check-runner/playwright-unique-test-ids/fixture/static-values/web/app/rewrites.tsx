import { IMPORTED_MIXED } from "./ids";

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
  let appended = "append-old";
  appended += "-x";
  let looped = "loop-old";
  for (looped of props.list) if (looped) break;
  let defaulted = "default-old";
  ({ id: defaulted = defaulted } = props);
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
      <button data-testid={appended} />
      <button data-testid={looped} />
      <button data-testid={defaulted} />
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
      <button data-testid="append-old" />
      <button data-testid="loop-old" />
      <button data-testid="default-old" />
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

// One member can be read, but each read may give another one: no duplicates.
const MIXED = { home: "mixed-home", user: `mixed-${window.name}` };
const SPARSE = { home: "sparse-home", none: null };
const GROWN: any = { home: "grown-home" };
GROWN.other = window.name;
// Every read of a map with one member gives that member.
const SINGLE = { home: "single-home" };

export function Tabs({ left, right }: { left: "home"; right: "home" }) {
  const inner: any = { home: "inner-home" };
  inner.other = window.name;
  return (
    <nav>
      <a data-testid={MIXED[left]} />
      <a data-testid={MIXED[right]} />
      <a data-testid={IMPORTED_MIXED[left]} />
      <a data-testid={IMPORTED_MIXED[right]} />
      <a data-testid={SPARSE[left]} />
      <a data-testid={SPARSE[right]} />
      <a data-testid={GROWN[left]} />
      <a data-testid={GROWN[right]} />
      <a data-testid={inner[left]} />
      <a data-testid={inner[right]} />
      <a data-testid={SINGLE[left]} />
      <a data-testid={SINGLE[right]} />
    </nav>
  );
}
