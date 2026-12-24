// One literal twin for each value in forms.tsx.
export function Recovered() {
  return (
    <form>
      <button id="shared" />
      <button id="component-const" />
      <button id="module-const" />
      <button id="helper-init" />
      <button id="direct-helper" />
      <button id="imported-helper" />
      <button id="module-member" />
      <button id="quoted-member" />
      <button id="imported-member" />
      <button id="member-init" />
      <button id="arrow-init" />
      <button id="computed-one" />
      <button id="computed-two" />
      <button id="direct-computed" />
      <button id="exported-later" />
      <button id="ternary-on" />
      <button id="ternary-off" />
      <button id="if-branch" />
      <button id="else-branch" />
      <button id="outside-root" />
    </form>
  );
}

// One literal twin for each value in writes.tsx.
export function Written() {
  return (
    <form>
      <button id="mixed-branch" />
      <button id="braceless-if" />
      <button id="callback-write" />
      <button id="nullish-fallback" />
      <button id="any-member" />
      <button id="exported-any" />
    </form>
  );
}

// One literal twin for each value that silent.tsx must not produce.
export function Unresolved() {
  return (
    <form>
      <button id="imported-other-member" />
      <button id="prop-named" />
      <button id="callback-local" />
      <button id="changed" />
      <button id="prop-map" />
      <button id="written-map" />
      <button id="spread-map" />
      <button id="partial-map" />
      <button id="echoed-argument" />
    </form>
  );
}
