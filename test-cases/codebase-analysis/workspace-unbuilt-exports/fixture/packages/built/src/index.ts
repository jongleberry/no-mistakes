export interface Shape {
  sides: number;
}

export function sides(shape: Shape): number {
  return shape.sides;
}
