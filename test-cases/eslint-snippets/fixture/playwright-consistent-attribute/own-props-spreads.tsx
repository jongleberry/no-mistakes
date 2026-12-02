import type { ComponentProps, Ref } from "react";
import React, { forwardRef, memo } from "react";

declare const extraProps: Record<string, unknown>;
declare const items: Array<Record<string, unknown>>;
declare const dynamicKey: string;
declare function useField(props: ComponentProps<"input">): void;
declare function getInspector(): { read(props: ComponentProps<"input">): void };
declare function getProps(): Record<string, unknown>;

export function Input(props: ComponentProps<"input">) {
  useField(props);
  getInspector().read(props);
  const { cls = props.className } = extraProps;
  let readAlias: ComponentProps<"input">;
  readAlias = props;
  const copy: Record<string, unknown> = { ...props };
  copy["data-testid"] = "copy-only";
  void cls;
  void readAlias;
  void props.className;
  return <input data-pw="input" className={props.className} {...props} />;
}

export function RestInput({ className, ...rest }: ComponentProps<"input">) {
  return <input data-pw="rest-input" className={className} {...rest} />;
}

export function BodyRestInput(props: ComponentProps<"input">) {
  const { className, ...rest } = props;
  return <input data-pw="body-rest-input" className={className} {...rest} />;
}

export const ArrowInput = (props: ComponentProps<"input">) => (
  <input data-pw="arrow-input" {...props} />
);

export const ForwardedInput = forwardRef<HTMLInputElement, ComponentProps<"input">>(
  function ForwardedInput({ className, ...rest }, ref: Ref<HTMLInputElement>) {
    return <input ref={ref} data-pw="forwarded-input" className={className} {...rest} />;
  },
);

export const MemoInput = React.memo(
  React.forwardRef<HTMLInputElement, ComponentProps<"input">>((props, ref) => (
    <input ref={ref} data-pw="memo-input" {...props} />
  )),
);

export const DefaultedInput = memo((props: ComponentProps<"input"> = {}) => (
  <input data-pw="defaulted-input" {...props} />
));

export function ExcludedDefaultRest({
  "data-testid": _ignored,
  ...rest
}: Record<string, unknown> = { "data-testid": "bad", className: "field" }) {
  void _ignored;
  return <input data-pw="excluded-default" {...rest} />;
}

export function ExcludedBodyRest(
  props: Record<string, unknown> = { "data-testid": "bad", className: "field" },
) {
  const { ["data-testid"]: _ignored, [dynamicKey]: _other, ...rest } = props;
  void _ignored;
  void _other;
  return <input data-pw="excluded-body" {...rest} />;
}

export function NestedExcludedDefaultRest(
  props: Record<string, unknown> = { "data-testid": "bad" },
) {
  const Inner = ({ "data-testid": _ignored, ...rest }: Record<string, unknown> = props) => {
    void _ignored;
    return <input data-pw="nested-excluded-default" {...rest} />;
  };
  return <Inner />;
}

export function AllSelectorsExcludedDefault({
  "data-testid": _testId,
  "data-pw": _pw,
  ...rest
}: Record<string, unknown> = extraProps) {
  void _testId;
  void _pw;
  return <input data-pw="all-excluded" {...rest} />;
}

export function ForOfReadProps(props: ComponentProps<"input"> & { entries: string[] }) {
  for (const entry of props.entries) {
    void entry;
  }
  return <input data-pw="for-of-read" {...props} />;
}

export const InlineCombinedInput = (props: ComponentProps<"input">) => {
  const snapshot = Object.assign({}, props);
  void snapshot;
  return <input {...{ className: "field", ...props, ...props }} />;
};

export function ThisTypedInput(this: void, props: ComponentProps<"input">) {
  return <input data-pw="this-input" {...props} />;
}

export function makeBadgedInput(badge: string) {
  return function BadgedInput(props: ComponentProps<"input">) {
    return <input data-badge={badge} {...props} />;
  };
}

export const Namespace: {
  Field: (props: ComponentProps<"input">) => JSX.Element;
  QuotedField: (props: ComponentProps<"input">) => JSX.Element;
  Extra?: (props: ComponentProps<"input">) => JSX.Element;
} = {
  Field: (props: ComponentProps<"input">) => <input {...props} />,
  "QuotedField": (props: ComponentProps<"input">) => <input {...props} />,
};

Namespace.Extra = (props: ComponentProps<"input">) => <input {...props} />;

export let AssignedInput: (props: ComponentProps<"input">) => JSX.Element;
AssignedInput = (props: ComponentProps<"input">) => <input {...props} />;

export function FormWithConflictingCaller() {
  return <Input data-testid="email" />;
}

export function UnrelatedSpread(props: ComponentProps<"input">) {
  return <input {...extraProps} {...props} />;
}

export function InlineConflictingWithOwnProps(props: ComponentProps<"input">) {
  return <input {...{ "data-testid": "bad", ...props }} />;
}

export function DefaultedConflictingInput(
  props: Record<string, unknown> = { "data-testid": "bad" },
) {
  return <input {...props} />;
}

export function UnexcludedDefaultRest({
  className,
  ...rest
}: Record<string, unknown> = { "data-testid": "bad", className: "field" }) {
  return <input className={String(className)} {...rest} />;
}

export function PartialSelectorsExcludedDefault({
  "data-pw": _pw,
  ...rest
}: Record<string, unknown> = extraProps) {
  void _pw;
  return <input {...rest} />;
}

export function SelfDefaultInput(props: Record<string, unknown> = props) {
  return <input {...props} />;
}

export function NonRestProp({ inputProps }: { inputProps: Record<string, unknown> }) {
  return <input {...inputProps} />;
}

export function NestedRestProp({ nested: { ...rest } }: { nested: Record<string, unknown> }) {
  return <input {...rest} />;
}

export function CallRestProp() {
  const { ...rest } = getProps();
  return <input {...rest} />;
}

export function ShadowedProps(props: ComponentProps<"input">) {
  {
    const props = extraProps;
    return <input {...props} />;
  }
}

export function ReassignedProps(props: Record<string, unknown>) {
  props = extraProps;
  return <input {...props} />;
}

export function MutatedProps(props: Record<string, unknown>) {
  props["data-testid"] = "bad";
  return <input {...props} />;
}

export function UpdatedProps(props: Record<string, number>) {
  props["data-testid"]++;
  return <input {...props} />;
}

export function DeletedProps(props: Record<string, unknown>) {
  delete props["data-pw"];
  return <input {...props} />;
}

export function ForInMutatedProps(props: Record<string, unknown>) {
  for (props["data-testid"] in extraProps) {
    break;
  }
  return <input {...props} />;
}

export function ForOfMutatedProps(props: Record<string, unknown>) {
  for (props["data-testid"] of items) {
    break;
  }
  return <input {...props} />;
}

export function DestructuredMutatedProps(props: Record<string, unknown>) {
  ({ a: props["data-testid"] } = extraProps);
  return <input {...props} />;
}

export function DefaultedDestructuredMutatedProps(props: Record<string, unknown>) {
  ({ value: props["data-testid"] = "bad" } = extraProps);
  return <input {...props} />;
}

export function ArrayDestructuredMutatedProps(props: Record<string, unknown>) {
  [props["data-testid"]] = ["bad"];
  return <input {...props} />;
}

export function RestDestructuredMutatedProps(props: Record<string, unknown>) {
  [...props["data-testid"]] = ["bad"];
  return <input {...props} />;
}

export function ObjectRestDestructuredMutatedProps(props: Record<string, unknown>) {
  ({ ...props["data-testid"] } = extraProps);
  return <input {...props} />;
}

export function AssignmentAliasedMutatedProps(props: Record<string, unknown>) {
  let alias: Record<string, unknown>;
  alias = props;
  alias["data-testid"] = "bad";
  return <input {...props} />;
}

export function ObjectAssignMutatedProps(props: Record<string, unknown>) {
  Object.assign(props, extraProps);
  return <input {...props} />;
}

export function ReflectSetMutatedProps(props: Record<string, unknown>) {
  Reflect.set(props, "data-testid", "bad");
  return <input {...props} />;
}

export function MutatedBeforeRest(props: Record<string, unknown>) {
  const alias = props;
  alias["data-testid"] = "bad";
  const { className, ...rest } = props;
  return <input className={String(className)} {...rest} />;
}

export function NonComponentCallback() {
  return (
    <ul>
      {items.map((item) => (
        <li {...item} />
      ))}
      {items.map(function Item(item) {
        return <li {...item} />;
      })}
    </ul>
  );
}

export function renderInputHelper(props: Record<string, unknown>) {
  return <input {...props} />;
}

export const lowercaseArrowHelper = (props: Record<string, unknown>) => <input {...props} />;

export function* GeneratorComponent(props: Record<string, unknown>) {
  yield <input {...props} />;
}
