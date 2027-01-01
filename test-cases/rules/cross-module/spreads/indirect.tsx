const Box = (props: object) => <div {...props} />;

function Changed(props: object) {
  const ignored = delete arguments[0]["data-testid"];
  return <Box {...props} />;
}

export const view = <Changed {...{ "data-testid": "bad" }} />;
