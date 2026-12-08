import { saveAction } from '../src/save';

export function SaveButton() {
  return <button data-testid="save-btn">{saveAction()}</button>;
}
