use std::{
    env,
    ffi::OsString,
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use workbench_client::{
    application::admission::CallerProfile,
    infrastructure::{
        locator::read_descriptor,
        session::{ModelSelection, SessionClient},
    },
};
use workbench_protocol::operations::agent::{AgentDescriptorDto, ProviderSessionDto};

use crate::chat::Chat;

const USAGE: &str = "aw --acp <agent> [--model <model>[/<effort>]] [--effort <level>] [--new | --resume] [--descriptor <server.json>] [directory]\naw-tui [--descriptor <server.json>]";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

pub struct Options {
    pub descriptor: PathBuf,
    pub direct: Option<Direct>,
}

pub struct Direct {
    directory: PathBuf,
    agent: String,
    model: Option<String>,
    effort: Option<String>,
    resume: bool,
}

impl Options {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> io::Result<Option<Self>> {
        let (mut descriptor, mut directory, mut agent, mut model, mut effort, mut resume) =
            (None, None, None, None, None, None);
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .filter(|v| !v.is_empty() && !v.to_string_lossy().starts_with("--"))
                    .ok_or_else(|| invalid(format!("Missing value for {}", arg.to_string_lossy())))
            };
            let mut string = || {
                value()?
                    .into_string()
                    .map_err(|_| invalid("Expected UTF-8 option value"))
            };
            match arg.to_str() {
                Some("-h" | "--help") => {
                    println!("{USAGE}");
                    return Ok(None);
                }
                Some("--descriptor") if descriptor.is_none() => {
                    descriptor = Some(PathBuf::from(value()?))
                }
                Some("--acp") if agent.is_none() => agent = Some(string()?),
                Some("--model") if model.is_none() => model = Some(string()?),
                Some("--effort") if effort.is_none() => effort = Some(string()?),
                Some("--new" | "--resume") if resume.is_none() => resume = Some(arg == "--resume"),
                _ if !arg.to_string_lossy().starts_with('-') && directory.is_none() => {
                    directory = Some(PathBuf::from(arg))
                }
                _ => return Err(invalid(USAGE)),
            }
        }
        if agent.is_none()
            && (model.is_some() || effort.is_some() || directory.is_some() || resume.is_some())
        {
            return Err(invalid(USAGE));
        }
        let descriptor = descriptor
            .or_else(|| env::var_os("AW_SERVER_DESCRIPTOR").map(PathBuf::from))
            .or_else(|| {
                dirs::data_dir()
                    .map(|d| d.join("com.yoophi.agentic-workbench/workbench/server/server.json"))
            })
            .ok_or_else(|| invalid("Specify --descriptor or AW_SERVER_DESCRIPTOR"))?;
        Ok(Some(Self {
            descriptor,
            direct: agent.map(|agent| Direct {
                directory: directory.unwrap_or_else(|| ".".into()),
                agent,
                model,
                effort,
                resume: resume.unwrap_or(false),
            }),
        }))
    }
}

fn git(directory: &Path, args: &[&str]) -> io::Result<std::process::Output> {
    Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
}

// A linked checkout and its primary checkout share one AW project but use separate benches.
fn roots(directory: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let directory = fs::canonicalize(directory)?;
    if !directory.is_dir() {
        return Err(invalid("Expected a directory"));
    }
    let top = git(&directory, &["rev-parse", "--show-toplevel"])?;
    if !top.status.success() {
        let message = String::from_utf8_lossy(&top.stderr);
        if message.contains("not a git repository") {
            return Ok((directory.clone(), directory));
        }
        return Err(invalid(message.trim()));
    }
    let path = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(PathBuf::from)
            .map_err(|_| invalid("AW paths must be UTF-8"))
    };
    let checkout = fs::canonicalize(path(top.stdout.strip_suffix(b"\n").unwrap_or(&top.stdout))?)?;
    let list = git(&checkout, &["worktree", "list", "--porcelain", "-z"])?;
    if !list.status.success() {
        return Err(invalid(String::from_utf8_lossy(&list.stderr).trim()));
    }
    let mut fields = list.stdout.split(|b| *b == 0);
    let primary = fields
        .next()
        .and_then(|s| s.strip_prefix(b"worktree "))
        .ok_or_else(|| invalid("Missing primary Git worktree"))?;
    let project = fs::canonicalize(path(primary)?)?;
    Ok((project, checkout))
}

pub struct Prepared {
    bench: String,
    client: SessionClient,
    cwd: String,
    agent: String,
    saved: Option<ProviderSessionDto>,
    model: ModelSelection,
}

impl Prepared {
    pub fn start(self) -> Chat {
        Chat::direct(
            self.client,
            self.cwd,
            self.bench,
            self.agent,
            self.saved,
            self.model,
        )
    }
}

fn selection(
    agent: &AgentDescriptorDto,
    model: Option<String>,
    effort: Option<String>,
) -> io::Result<ModelSelection> {
    let mut selection = ModelSelection { model, effort };
    if let Some(model) = &selection.model {
        if selection.effort.is_none() && !agent.models.iter().any(|m| &m.id == model) {
            if let Some((id, suffix)) = model.rsplit_once('/') {
                if agent.efforts.iter().any(|e| e.id == suffix)
                    || (agent.efforts.is_empty()
                        && matches!(
                            suffix,
                            "minimal" | "low" | "medium" | "high" | "xhigh" | "max" | "ultra"
                        ))
                {
                    if id.is_empty() {
                        return Err(invalid("Missing model ID"));
                    }
                    selection.effort = Some(suffix.to_owned());
                    selection.model = Some(id.to_owned());
                }
            }
        }
    }
    if let Some(level) = &selection.effort {
        if !agent.efforts.is_empty() && !agent.efforts.iter().any(|e| &e.id == level) {
            return Err(invalid(format!("Unknown effort {level} for {}", agent.id)));
        }
    }
    Ok(selection)
}

impl Direct {
    pub async fn prepare(self, descriptor: &Path) -> io::Result<Prepared> {
        let (project, cwd) = roots(&self.directory)?;
        let endpoint = read_descriptor(descriptor, CallerProfile::Owner)
            .map_err(|e| io::Error::other(format!("{}: {e}", descriptor.display())))?;
        let client = SessionClient::new(Arc::new(endpoint));
        let agents = client.agents().await.map_err(io::Error::other)?;
        let agent = agents.iter().find(|a| a.id == self.agent).ok_or_else(|| {
            invalid(format!(
                "Unknown agent {}. Available: {}",
                self.agent,
                agents
                    .iter()
                    .map(|a| a.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        let model = selection(agent, self.model, self.effort)?;
        let cwd = cwd
            .to_str()
            .ok_or_else(|| invalid("AW paths must be UTF-8"))?
            .to_owned();
        let saved = if self.resume {
            Some(
                client
                    .saved(&self.agent, &cwd)
                    .await
                    .map_err(io::Error::other)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| {
                        invalid(format!(
                            "No saved {} session in {cwd}. Use --new to start one.",
                            self.agent
                        ))
                    })?,
            )
        } else {
            None
        };

        // Concurrent launches for different worktrees can discover the same missing project.
        let lock_path = descriptor.with_file_name("aw-project-registration.lock");
        let _registration = tokio::task::spawn_blocking(move || -> io::Result<_> {
            let file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(lock_path)?;
            file.lock()?;
            Ok(file)
        })
        .await
        .map_err(io::Error::other)??;
        let projects = client.projects().await.map_err(io::Error::other)?;
        if !projects.iter().any(|p| {
            Path::new(&p.working_directory) == project
                || fs::canonicalize(&p.working_directory).is_ok_and(|path| path == project)
        }) {
            let path = project
                .to_str()
                .ok_or_else(|| invalid("AW paths must be UTF-8"))?;
            let name = project.file_name().and_then(|p| p.to_str()).unwrap_or(path);
            client
                .register_project(name, path)
                .await
                .map_err(io::Error::other)?;
        }
        let bench = client
            .bench_for_directory(&cwd)
            .await
            .map_err(io::Error::other)?;
        Ok(Prepared {
            bench,
            client,
            cwd,
            agent: self.agent,
            saved,
            model,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use workbench_protocol::operations::agent::AgentOptionDescriptorDto;

    #[test]
    fn prefers_exact_model_id_then_recognized_effort_suffix() {
        let agent = AgentDescriptorDto {
            id: "codex".into(),
            label: "Codex".into(),
            command: "test".into(),
            models: vec![AgentOptionDescriptorDto {
                id: "vendor/medium".into(),
                label: "model".into(),
            }],
            efforts: vec![AgentOptionDescriptorDto {
                id: "medium".into(),
                label: "Medium".into(),
            }],
            runtime_version: None,
            context_sizes: vec![],
        };
        let exact = selection(&agent, Some("vendor/medium".into()), None).unwrap();
        assert_eq!(exact.model.as_deref(), Some("vendor/medium"));
        assert!(exact.effort.is_none());
        let split = selection(&agent, Some("gpt-6.2-sol/medium".into()), None).unwrap();
        assert_eq!(split.model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(split.effort.as_deref(), Some("medium"));
    }
}
