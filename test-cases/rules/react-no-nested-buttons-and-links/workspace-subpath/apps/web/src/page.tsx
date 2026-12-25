import { RootButton } from "@acme/ui";
import { ActionButton } from "@acme/ui/action-button";
import { ExternalNamed } from "some-external-pkg";

export const Page = () => (
  <>
    <ActionButton>
      <a href="/items">Items</a>
    </ActionButton>
    <RootButton>Save</RootButton>
    <ExternalNamed>
      <a href="/items">Items</a>
    </ExternalNamed>
  </>
);
