import { ActionButton } from "@acme/ui/action-button";
import { RootButton } from "@acme/ui";

export function SaveButton({ children }: { children: React.ReactNode }) {
  return <ActionButton>{children}</ActionButton>;
}

export function CleanSaveButton({ children }: { children: React.ReactNode }) {
  return <RootButton>{children}</RootButton>;
}
