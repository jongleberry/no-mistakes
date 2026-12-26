type Hue = "red";
export type Palette<Hue> = Hue | "blue";
type Warm = Hue | "amber";
type Cool = Hue | "blue";
export type Shared = Warm | Cool;
export type Expected = "red" | "amber" | "blue";
