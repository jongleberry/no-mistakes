declare const props: Record<string, unknown>;
declare const Content: (props: Record<string, unknown>) => JSX.Element;
declare const Foo: { Bar: (props: Record<string, unknown>) => JSX.Element };

export function Page() {
  return (
    <>
      <Content {...props} />
      <Foo.Bar {...props} />
      <Content {...{ "data-testid": "save", ...props }} />
      <div {...props} />
      <Content {...{ ...{ "data-testid": "save" } }} />
      <Foo.Bar {...{ ...({ ...{ "data-pw": "save" }, ...props } as const) }} />
      <Content {...{ ...{ ...props, title: "Save" } }} />
      <Content {...localProps} />
      <div {...{ ...{ "data-pw": "save" } }} />
    </>
  );
}

const localProps = { "data-testid": "save" };
