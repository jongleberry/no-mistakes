use clap::{Args, ValueEnum};
use no_mistakes::skills::{list_skills, skill_document};
use std::process::ExitCode;

#[derive(Copy, Clone, ValueEnum)]
enum SkillFormat {
    Text,
    Json,
}

#[derive(Args, Clone)]
pub struct SkillArgs {
    /// Skill to print (`no-mistakes` or a `*-rules` skill). Omit to list every skill.
    name: Option<String>,
    /// `text` prints SKILL.md (or one `name: description` line per skill); `json` prints an object.
    #[arg(long, value_enum, default_value_t = SkillFormat::Text)]
    format: SkillFormat,
}

pub fn run(args: SkillArgs) -> anyhow::Result<ExitCode> {
    let json = matches!(args.format, SkillFormat::Json);
    match args.name {
        Some(name) => {
            let document = skill_document(&name)?;
            if json {
                println!("{}", serde_json::to_string(&document)?);
            } else {
                print!("{}", document.text);
            }
        }
        None => {
            let skills = list_skills()?;
            if json {
                println!("{}", serde_json::to_string(&skills)?);
            } else {
                for skill in skills.skills {
                    println!("{}: {}", skill.name, skill.description);
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
