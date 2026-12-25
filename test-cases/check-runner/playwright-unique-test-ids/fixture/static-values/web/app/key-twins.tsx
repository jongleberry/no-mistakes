// One literal twin for each member that keys.tsx puts on the page.
export function KeyTwins() {
  return (
    <form>
      <button data-testid="step-first" />
      <button data-testid="action-save" />
      <button data-testid="level-high" />
      <button data-testid="shared-step-first" />
      <button data-testid="far-key-save" />
      <button data-testid="mode-save" />
      <button data-testid="pick-save" />
      <button data-testid="pick-drop" />
      <button data-testid="shared-step-second" />
      <button data-testid="exported-pick" />
    </form>
  );
}

// And one for each member that it does not name.
export function OtherMembers() {
  return (
    <form>
      <button data-testid="step-second" />
      <button data-testid="action-drop" />
      <button data-testid="level-low" />
      <button data-testid="pick-spare" />
      <button data-testid="exported-pick-drop" />
    </form>
  );
}
