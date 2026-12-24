const icons = new Map();

// Not a module loader: it reads a table by key.
function require(name) {
  return icons.get(name);
}

export const drawArrow = (canvas) => require('./arrow').draw(canvas);
export const drawCircle = (canvas) => require('./circle').draw(canvas);
