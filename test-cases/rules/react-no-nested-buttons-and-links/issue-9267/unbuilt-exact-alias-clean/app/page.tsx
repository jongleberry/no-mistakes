import Button from "../packages/button/src/button";
import LinkButton from "../packages/link/src/link-button";
import CleanButton from "../packages/other/src/clean-button";

export function App() {
  return (
    <div>
      <Button>Button</Button>
      <LinkButton>Link</LinkButton>
      <CleanButton>Clean</CleanButton>
    </div>
  );
}
