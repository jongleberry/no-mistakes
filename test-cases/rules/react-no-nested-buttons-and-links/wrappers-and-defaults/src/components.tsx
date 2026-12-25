import type { ReactNode } from "react";

const fallback = "Fallback";

function Text({ children }: { children?: ReactNode }) {
  return <span>{children}</span>;
}

const UI = {
  Text,
};

export function ParagraphButton({ children }: { children?: ReactNode }) {
  return <button type="button"><p>{children}</p></button>;
}

export function TextWrapperButton({ children }: { children?: ReactNode }) {
  return <button type="button"><Text>{children}</Text></button>;
}

export function MemberWrapperButton({ children }: { children?: ReactNode }) {
  return <button type="button"><UI.Text>{children}</UI.Text></button>;
}

export function DefaultTextButton({ children = "Save" }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}

export function DestructuredDefaultButton(props: { children?: ReactNode }) {
  const { children = null } = props;
  return <button type="button">{children}</button>;
}

export function DefaultControlButton({
  children = <a href="/help">Help</a>,
}: {
  children?: ReactNode;
}) {
  return <button type="button">{children}</button>;
}

export function DefaultExprButton({ children = fallback }: { children?: ReactNode }) {
  return <button type="button">{children}</button>;
}

function Label({ children }: { children?: ReactNode }) {
  return <span>{children}</span>;
}

export function WrappedSpreadButton(props: { children?: ReactNode }) {
  return (
    <button type="button">
      <Text>
        <Label {...props} />
      </Text>
    </button>
  );
}

export function SuppressedDefaultControlButton({
  // no-mistakes-disable-next-line react-no-nested-buttons-and-links -- documented default
  children = <a href="/help">Help</a>,
}: {
  children?: ReactNode;
}) {
  return <button type="button">{children}</button>;
}
