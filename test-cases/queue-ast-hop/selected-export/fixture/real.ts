export default async (task) => save(task.data);
export function run(task) { return save(task.data); }
export const filter = async (task, job) => { if (task.name === "a") return save(task.data); };
function other(task) { if (task.name === "a") return special(task.data); return save(task.data); }
export { other };
