import { readFileSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";

function readMetadata(path: string) {
  const index = JSON.parse(readFileSync(path, "utf8"));
  for (const skill of index.skills) {
    delete skill.version;
  }
  return index;
}

export function compareSkillsIndexes(committed: string, generated: string) {
  if (!isDeepStrictEqual(readMetadata(committed), readMetadata(generated))) {
    throw new Error(
      `${committed} is out of date. Update the skill entries and file lists while preserving existing version hashes.`,
    );
  }
}

if (import.meta.main) {
  const [, , committed, generated] = process.argv;
  try {
    compareSkillsIndexes(committed, generated);
    console.log(`Skills index metadata matches: ${committed}`);
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  }
}
