/** One bundled agent skill: its name and the one-line `description` from its SKILL.md frontmatter. */
export interface SkillSummary {
  name: string;
  description: string;
}

/** Result of `listSkills()` / `no-mistakes skill --format json`. */
export interface SkillList {
  skills: SkillSummary[];
}

/** Options for `getSkill()`. */
export interface GetSkillOptions {
  /** `no-mistakes` or a `*-rules` skill name from `listSkills()`. Unknown names reject with the valid names. */
  name: string;
}

/** Result of `getSkill()` / `no-mistakes skill <name> --format json`. */
export interface SkillDocument extends SkillSummary {
  /** The full SKILL.md text, frontmatter included; bundled `references/` files are not included. */
  text: string;
}
