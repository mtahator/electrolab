//! Provenance (contract: `workspace.add_provenance` …): one JSON file per entry in
//! `provenance/` of the library folder, readable by the person and by other programs.

use std::path::PathBuf;
use std::sync::Arc;

use ep_bus::{CommandError, Cx};
use ep_workspace_contract::{EditProvenance, ForgetProvenance, GetProvenance, Provenance, errors};

use super::Workspace;

/// Longest text kept in one entry (characters).
const MAX_TEXT: usize = 20_000;
/// Entries listed when no limit is given.
const LISTED: u32 = 500;

fn bad(message: &str) -> CommandError {
    CommandError::InvalidInput {
        message: message.into(),
    }
}

fn check_id(id: &str) -> Result<(), CommandError> {
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(bad("an entry id is letters, digits and -"));
    }
    Ok(())
}

fn cut(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

fn read_all(dir: &std::path::Path) -> Vec<Provenance> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<Provenance>(&std::fs::read(e.path()).ok()?).ok())
        .collect()
}

fn write(dir: &std::path::Path, p: &Provenance) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_vec_pretty(p).map_err(std::io::Error::other)?;
    let (part, file) = (
        dir.join(format!("{}.part", p.id)),
        dir.join(format!("{}.json", p.id)),
    );
    std::fs::write(&part, text)?;
    std::fs::rename(part, file)
}

fn io(e: impl std::fmt::Display) -> CommandError {
    CommandError::failed(errors::IO, e.to_string())
}

impl Workspace {
    fn provenance_dir(&self) -> Result<PathBuf, CommandError> {
        self.project_folder()
            .map(|(_, dir)| dir.join("provenance"))
            .ok_or_else(|| CommandError::failed(errors::NO_PROJECT, "open a library first"))
    }

    pub(crate) async fn add_provenance(
        self: Arc<Self>,
        _cx: Cx,
        mut i: Provenance,
    ) -> Result<(), CommandError> {
        self.require()?;
        check_id(&i.id)?;
        i.text = cut(&i.text);
        i.edited = i.edited.as_deref().map(cut);
        let dir = self.provenance_dir()?;
        tokio::task::spawn_blocking(move || write(&dir, &i))
            .await
            .map_err(io)?
            .map_err(io)
    }

    pub(crate) async fn provenance(
        self: Arc<Self>,
        _cx: Cx,
        i: GetProvenance,
    ) -> Result<Vec<Provenance>, CommandError> {
        self.require()?;
        let dir = self.provenance_dir()?;
        let limit = i.limit.unwrap_or(LISTED) as usize;
        tokio::task::spawn_blocking(move || {
            let mut all: Vec<Provenance> = read_all(&dir)
                .into_iter()
                .filter(|p| i.paper.is_none_or(|x| p.paper == Some(x)))
                .collect();
            all.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| b.id.cmp(&a.id)));
            all.truncate(limit);
            all
        })
        .await
        .map_err(io)
    }

    pub(crate) async fn edit_provenance(
        self: Arc<Self>,
        _cx: Cx,
        i: EditProvenance,
    ) -> Result<Provenance, CommandError> {
        self.require()?;
        check_id(&i.id)?;
        let dir = self.provenance_dir()?;
        tokio::task::spawn_blocking(move || {
            let file = dir.join(format!("{}.json", i.id));
            let mut p: Provenance = std::fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .ok_or_else(|| CommandError::failed(errors::NOT_FOUND, i.id.clone()))?;
            let text = i.text.trim();
            p.edited = (!text.is_empty()).then(|| cut(text));
            write(&dir, &p).map_err(io)?;
            Ok(p)
        })
        .await
        .map_err(io)?
    }

    pub(crate) async fn forget_provenance(
        self: Arc<Self>,
        _cx: Cx,
        i: ForgetProvenance,
    ) -> Result<(), CommandError> {
        self.require()?;
        for id in &i.ids {
            check_id(id)?;
        }
        let dir = self.provenance_dir()?;
        tokio::task::spawn_blocking(move || {
            for id in i.ids {
                match std::fs::remove_file(dir.join(format!("{id}.json"))) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(e)),
                    _ => {}
                }
            }
            Ok(())
        })
        .await
        .map_err(io)?
    }
}
