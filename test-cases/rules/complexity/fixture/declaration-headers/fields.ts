class Fields {
  @dec
  // no-mistakes-disable-next-line complexity -- field
  field =
    (x: boolean) => x ? 1 : 0;

  // no-mistakes-disable-next-line complexity -- decorator
  @dec
  other =
    (x: boolean) => x ? 1 : 0;

  @dec
  last =
    // no-mistakes-disable-next-line complexity -- arrow
    (x: boolean) => x ? 1 : 0;

  neighbor =
    (x: boolean) => x ? 1 : 0;
}
