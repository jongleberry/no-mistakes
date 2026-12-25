import { JsButton } from "./js-button";
import { JsCleanButton } from "./js-clean-button";

export default function Home() {
  return (
    <div>
      <JsButton>
        <a href="/items">Items</a>
      </JsButton>
      <JsCleanButton>Save</JsCleanButton>
    </div>
  );
}
