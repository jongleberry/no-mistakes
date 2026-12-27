import { actions as defaults, actions as buttons, labels, labels as text } from "./ids";

defaults.cancel = "back";
const copy = { ...labels, close: "dismiss" };

export function Toolbar() {
  return (
    <>
      <button data-testid={buttons.open}>Open</button>
      <button data-testid="open">Open again</button>
      <button data-testid={text.close}>Close</button>
      <button data-testid="close">Close again</button>
      <button data-testid={copy.close}>Dismiss</button>
    </>
  );
}
