// One literal twin for each member that keys.tsx puts on the page.
export function KeyTwins() {
  return (
    <form>
      <button id="step-first" />
      <button id="action-save" />
      <button id="level-high" />
      <button id="shared-step-first" />
      <button id="far-key-save" />
      <button id="mode-save" />
      <button id="pick-save" />
      <button id="pick-drop" />
      <button id="shared-step-second" />
      <button id="exported-pick" />
    </form>
  );
}

// And one for each member that it does not name.
export function OtherMembers() {
  return (
    <form>
      <button id="step-second" />
      <button id="action-drop" />
      <button id="level-low" />
      <button id="pick-spare" />
      <button id="exported-pick-drop" />
    </form>
  );
}
