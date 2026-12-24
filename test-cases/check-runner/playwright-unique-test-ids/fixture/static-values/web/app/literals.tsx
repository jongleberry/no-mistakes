// One literal twin for each value in forms.tsx.
export function Recovered() {
  return (
    <form>
      <button data-testid="shared" />
      <button data-testid="component-const" />
      <button data-testid="module-const" />
      <button data-testid="helper-init" />
      <button data-testid="direct-helper" />
      <button data-testid="imported-helper" />
      <button data-testid="module-member" />
      <button data-testid="quoted-member" />
      <button data-testid="imported-member" />
      <button data-testid="member-init" />
      <button data-testid="arrow-init" />
      <button data-testid="computed-one" />
      <button data-testid="computed-two" />
      <button data-testid="direct-computed" />
      <button data-testid="exported-later" />
      <button data-testid="ternary-on" />
      <button data-testid="ternary-off" />
      <button data-testid="if-branch" />
      <button data-testid="else-branch" />
      <button data-testid="outside-root" />
    </form>
  );
}

// One literal twin for each value in writes.tsx.
export function Written() {
  return (
    <form>
      <button data-testid="mixed-branch" />
      <button data-testid="braceless-if" />
      <button data-testid="callback-write" />
      <button data-testid="nullish-fallback" />
      <button data-testid="any-other" />
      <button data-testid="exported-other" />
    </form>
  );
}

// One literal twin for each value that silent.tsx must not produce.
export function Unresolved() {
  return (
    <form>
      <button data-testid="imported-other-member" />
      <button data-testid="prop-named" />
      <button data-testid="callback-local" />
      <button data-testid="changed" />
      <button data-testid="prop-map" />
      <button data-testid="written-map" />
      <button data-testid="spread-map" />
      <button data-testid="partial-map" />
      <button data-testid="echoed-argument" />
    </form>
  );
}

// More values that silent.tsx and writes.tsx must not produce.
export function WrittenOver() {
  return (
    <form>
      <button data-testid="any-member" />
      <button data-testid="exported-any" />
      <button data-testid="card-fallback" />
      <button data-testid="panel-fallback" />
      <button data-testid="row-fallback" />
      <button data-testid="note-fallback" />
      <button data-testid="imported-card-fallback" />
      <button data-testid="module-reassigned" />
      <button data-testid="module-conditional" />
      <button data-testid="imported-reassigned" />
    </form>
  );
}

// One literal twin for each helper value in forms.tsx.
export function HelperTwins() {
  return (
    <form>
      <button data-testid="tone-on" />
      <button data-testid="tone-off" />
      <button data-testid="badge-on" />
      <button data-testid="parameterless-fallback" />
      <button data-testid="size-small" />
      <button data-testid="size-large" />
      <button data-testid="row-open" />
      <button data-testid="row-closed" />
      <button data-testid="kind-a" />
      <button data-testid="kind-b" />
      <button data-testid="tab-fallback" />
    </form>
  );
}
