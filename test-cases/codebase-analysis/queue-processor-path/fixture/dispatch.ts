export default function dispatch(task) {
  return handlers[task.name](task);
}
