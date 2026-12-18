//! Store adapter of the Connections engine: the engine's own tables in SQLite (design §11.2,
//! through `ep-store` migrations) and the folder of installed knowledge packs (design §9.1).
//!
//! Tables that later steps need (units and paragraphs, equations, shadow papers, the
//! explanation cache) come with those steps as new migrations.
#![deny(missing_docs)]

use std::path::{Path, PathBuf};

use ep_connections_contract::profile::Profile;
use ep_connections_contract::{
    ChannelScore, Edge, EdgeKind, Evidence, EvidenceSource, MethodNode, MethodUse, NodeName,
    NodeRelation, PackInfo, PaperId, Relation, Side,
};
use ep_connections_core::ports::{PackShelf, PortError, PortResult, Tables};
use ep_store::rusqlite::{self, Connection, OptionalExtension, params};
use ep_store::{Migration, Store};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The engine's database file in a project folder.
pub const DATABASE: &str = "connections.sqlite";

/// Schema steps; never edit one that was released, add the next.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "edges, evidence, method nodes, names, relations, method uses, profiles",
    sql: "
        CREATE TABLE profile (paper TEXT PRIMARY KEY, version INTEGER NOT NULL, made_ms INTEGER NOT NULL);
        CREATE TABLE edge (
            id TEXT PRIMARY KEY, a TEXT NOT NULL, b TEXT NOT NULL, kind TEXT NOT NULL,
            confidence REAL NOT NULL, channels TEXT NOT NULL, explanation TEXT
        );
        CREATE INDEX edge_a ON edge(a);
        CREATE INDEX edge_b ON edge(b);
        CREATE TABLE evidence (
            edge TEXT NOT NULL REFERENCES edge(id) ON DELETE CASCADE, ord INTEGER NOT NULL,
            side TEXT NOT NULL, source TEXT NOT NULL, paper TEXT, page INTEGER, quote TEXT NOT NULL,
            PRIMARY KEY (edge, ord)
        );
        CREATE TABLE method_node (id TEXT PRIMARY KEY, name TEXT NOT NULL);
        CREATE TABLE node_name (
            node TEXT NOT NULL REFERENCES method_node(id) ON DELETE CASCADE, ord INTEGER NOT NULL,
            name TEXT NOT NULL, field TEXT, seen_in TEXT, PRIMARY KEY (node, ord)
        );
        CREATE TABLE node_relation (
            node TEXT NOT NULL REFERENCES method_node(id) ON DELETE CASCADE, ord INTEGER NOT NULL,
            relation TEXT NOT NULL, other TEXT NOT NULL, PRIMARY KEY (node, ord)
        );
        CREATE TABLE node_paper (
            node TEXT NOT NULL REFERENCES method_node(id) ON DELETE CASCADE, ord INTEGER NOT NULL,
            paper TEXT NOT NULL, PRIMARY KEY (node, ord)
        );
        CREATE TABLE method_use (
            paper TEXT NOT NULL, node TEXT NOT NULL, name_here TEXT NOT NULL, page INTEGER NOT NULL,
            quote TEXT NOT NULL, PRIMARY KEY (paper, page, name_here, node)
        );
    ",
}, Migration {
    version: 2,
    name: "whole profiles, and kept cards, explanations and sources",
    sql: "
        CREATE TABLE profile_data (paper TEXT PRIMARY KEY, json TEXT NOT NULL);
        CREATE TABLE memo (kind TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (kind, key));
    ",
}, Migration {
    version: 3,
    name: "what the two papers of an edge share",
    sql: "ALTER TABLE edge ADD COLUMN shared TEXT NOT NULL DEFAULT '[]';",
}];

fn port(e: impl std::fmt::Display) -> PortError {
    PortError(e.to_string())
}

/// An enum as its contract name (`same_equation`).
fn name<T: Serialize>(t: &T) -> rusqlite::Result<String> {
    match serde_json::to_value(t) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

/// A contract name back to its enum.
fn parse<T: DeserializeOwned>(s: &str) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(s.to_owned())).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn paper_of(s: &str) -> rusqlite::Result<PaperId> {
    s.parse().map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn write_edge(tx: &rusqlite::Transaction<'_>, e: &Edge, channels: &str) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM evidence WHERE edge = ?1", [&e.id])?;
    tx.execute("DELETE FROM edge WHERE id = ?1", [&e.id])?;
    let shared = serde_json::to_string(&e.shared)
        .map_err(|x| rusqlite::Error::ToSqlConversionFailure(Box::new(x)))?;
    tx.execute(
        "INSERT INTO edge (id, a, b, kind, confidence, channels, explanation, shared) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![e.id, e.a.to_string(), e.b.to_string(), name(&e.kind)?, e.confidence, channels, e.explanation, shared],
    )?;
    for (i, v) in (0_i64..).zip(&e.evidence) {
        tx.execute(
            "INSERT INTO evidence (edge, ord, side, source, paper, page, quote) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![e.id, i, name(&v.side)?, name(&v.source)?, v.paper.map(|p| p.to_string()), v.page, v.quote],
        )?;
    }
    Ok(())
}

fn write_node(tx: &rusqlite::Transaction<'_>, n: &MethodNode) -> rusqlite::Result<()> {
    for t in ["node_name", "node_relation", "node_paper"] {
        tx.execute(&format!("DELETE FROM {t} WHERE node = ?1"), [&n.id])?;
    }
    tx.execute("DELETE FROM method_node WHERE id = ?1", [&n.id])?;
    tx.execute(
        "INSERT INTO method_node (id, name) VALUES (?1, ?2)",
        params![n.id, n.name],
    )?;
    for (i, x) in (0_i64..).zip(&n.names) {
        tx.execute(
            "INSERT INTO node_name (node, ord, name, field, seen_in) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![n.id, i, x.name, x.field, x.seen_in],
        )?;
    }
    for (i, x) in (0_i64..).zip(&n.relations) {
        tx.execute(
            "INSERT INTO node_relation (node, ord, relation, other) VALUES (?1, ?2, ?3, ?4)",
            params![n.id, i, name(&x.relation)?, x.node],
        )?;
    }
    for (i, p) in (0_i64..).zip(&n.papers) {
        tx.execute(
            "INSERT INTO node_paper (node, ord, paper) VALUES (?1, ?2, ?3)",
            params![n.id, i, p.to_string()],
        )?;
    }
    Ok(())
}

/// The engine's tables in one SQLite file.
pub struct StoreTables {
    store: Store,
}

impl StoreTables {
    /// Open or create the tables in `folder` (the project folder).
    ///
    /// # Errors
    /// The database cannot be opened or migrated.
    pub fn open(folder: &Path) -> PortResult<Self> {
        Ok(Self {
            store: Store::open(folder.join(DATABASE), MIGRATIONS).map_err(port)?,
        })
    }

    fn read<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> PortResult<T> {
        self.store.read(f).map_err(port)
    }

    fn write(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> PortResult<()> {
        self.store.write(f).map_err(port)
    }
}

fn edges_where(c: &Connection, clause: &str, arg: &str) -> rusqlite::Result<Vec<Edge>> {
    let sql = format!(
        "SELECT id, a, b, kind, confidence, channels, explanation, shared FROM edge {clause} ORDER BY id"
    );
    let mut q = c.prepare(&sql)?;
    let rows = if clause.is_empty() {
        q.query([])?
    } else {
        q.query([arg])?
    };
    let mut edges = rows
        .mapped(|r| {
            let channels: String = r.get(5)?;
            Ok(Edge {
                id: r.get(0)?,
                a: paper_of(&r.get::<_, String>(1)?)?,
                b: paper_of(&r.get::<_, String>(2)?)?,
                kind: parse::<EdgeKind>(&r.get::<_, String>(3)?)?,
                confidence: r.get(4)?,
                channels: serde_json::from_str::<Vec<ChannelScore>>(&channels).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        5,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
                explanation: r.get(6)?,
                evidence: Vec::new(),
                // A list an older build could not have written reads as empty.
                shared: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
            })
        })
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut q = c.prepare(
        "SELECT side, source, paper, page, quote FROM evidence WHERE edge = ?1 ORDER BY ord",
    )?;
    for e in &mut edges {
        e.evidence = q
            .query_map([&e.id], |r| {
                let paper: Option<String> = r.get(2)?;
                Ok(Evidence {
                    side: parse::<Side>(&r.get::<_, String>(0)?)?,
                    source: parse::<EvidenceSource>(&r.get::<_, String>(1)?)?,
                    paper: paper.as_deref().map(paper_of).transpose()?,
                    page: r.get(3)?,
                    quote: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
    }
    Ok(edges)
}

impl Tables for StoreTables {
    fn edges(&self) -> PortResult<Vec<Edge>> {
        self.read(|c| edges_where(c, "", ""))
    }

    fn edges_of(&self, paper: PaperId) -> PortResult<Vec<Edge>> {
        self.read(|c| edges_where(c, "WHERE a = ?1 OR b = ?1", &paper.to_string()))
    }

    fn edge(&self, id: &str) -> PortResult<Option<Edge>> {
        self.read(|c| Ok(edges_where(c, "WHERE id = ?1", id)?.pop()))
    }

    fn put_edge(&self, e: &Edge) -> PortResult<()> {
        let channels = serde_json::to_string(&e.channels).map_err(port)?;
        self.write(|tx| write_edge(tx, e, &channels))
    }

    fn node(&self, id: &str) -> PortResult<Option<MethodNode>> {
        self.read(|c| {
            let Some(name) = c
                .query_row("SELECT name FROM method_node WHERE id = ?1", [id], |r| {
                    r.get::<_, String>(0)
                })
                .optional()?
            else {
                return Ok(None);
            };
            let names = c
                .prepare("SELECT name, field, seen_in FROM node_name WHERE node = ?1 ORDER BY ord")?
                .query_map([id], |r| {
                    Ok(NodeName {
                        name: r.get(0)?,
                        field: r.get(1)?,
                        seen_in: r.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let relations = c
                .prepare("SELECT relation, other FROM node_relation WHERE node = ?1 ORDER BY ord")?
                .query_map([id], |r| {
                    Ok(NodeRelation {
                        relation: parse::<Relation>(&r.get::<_, String>(0)?)?,
                        node: r.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let papers = c
                .prepare("SELECT paper FROM node_paper WHERE node = ?1 ORDER BY ord")?
                .query_map([id], |r| paper_of(&r.get::<_, String>(0)?))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Some(MethodNode {
                id: id.to_owned(),
                name,
                names,
                relations,
                papers,
            }))
        })
    }

    fn put_node(&self, n: &MethodNode) -> PortResult<()> {
        self.write(|tx| write_node(tx, n))
    }

    fn node_count(&self) -> PortResult<usize> {
        self.read(|c| {
            c.query_row("SELECT COUNT(*) FROM method_node", [], |r| {
                r.get::<_, i64>(0)
            })
        })
        .map(|n| usize::try_from(n).unwrap_or(0))
    }

    fn method_uses(&self, paper: PaperId) -> PortResult<Vec<MethodUse>> {
        self.read(|c| {
            c.prepare("SELECT node, name_here, page, quote FROM method_use WHERE paper = ?1 ORDER BY page, name_here, node")?
                .query_map([paper.to_string()], |r| Ok(MethodUse { node: r.get(0)?, name_here: r.get(1)?, page: r.get(2)?, quote: r.get(3)? }))?
                .collect()
        })
    }

    fn put_method_use(&self, paper: PaperId, u: &MethodUse) -> PortResult<()> {
        self.write(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO method_use (paper, node, name_here, page, quote) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![paper.to_string(), u.node, u.name_here, u.page, u.quote],
            )?;
            Ok(())
        })
    }

    fn profiled(&self) -> PortResult<Vec<PaperId>> {
        self.read(|c| {
            let mut papers = c
                .prepare("SELECT paper FROM profile")?
                .query_map([], |r| paper_of(&r.get::<_, String>(0)?))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            papers.sort();
            Ok(papers)
        })
    }

    fn put_profile(&self, paper: PaperId, version: u32, made_ms: i64) -> PortResult<()> {
        self.write(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO profile (paper, version, made_ms) VALUES (?1, ?2, ?3)",
                params![paper.to_string(), version, made_ms],
            )?;
            Ok(())
        })
    }

    fn profile_data(&self, paper: PaperId) -> PortResult<Option<Profile>> {
        let json: Option<String> = self.read(|c| {
            c.query_row(
                "SELECT json FROM profile_data WHERE paper = ?1",
                [paper.to_string()],
                |r| r.get(0),
            )
            .optional()
        })?;
        json.map(|j| serde_json::from_str(&j).map_err(port))
            .transpose()
    }

    fn put_profile_data(&self, p: &Profile) -> PortResult<()> {
        let json = serde_json::to_string(p).map_err(port)?;
        self.write(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO profile (paper, version, made_ms) VALUES (?1, ?2, ?3)",
                params![p.paper.to_string(), p.version, p.made_ms],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO profile_data (paper, json) VALUES (?1, ?2)",
                params![p.paper.to_string(), json],
            )?;
            Ok(())
        })
    }

    fn profiles(&self) -> PortResult<Vec<Profile>> {
        let rows: Vec<String> = self.read(|c| {
            c.prepare("SELECT json FROM profile_data ORDER BY paper")?
                .query_map([], |r| r.get(0))?
                .collect()
        })?;
        let mut v: Vec<Profile> = rows
            .iter()
            .map(|j| serde_json::from_str(j).map_err(port))
            .collect::<PortResult<_>>()?;
        v.sort_by_key(|p| p.paper);
        Ok(v)
    }

    fn replace_edges(&self, edges: &[Edge]) -> PortResult<()> {
        let channels: Vec<String> = edges
            .iter()
            .map(|e| serde_json::to_string(&e.channels))
            .collect::<Result<_, _>>()
            .map_err(port)?;
        self.write(|tx| {
            tx.execute("DELETE FROM evidence", [])?;
            tx.execute("DELETE FROM edge", [])?;
            for (e, c) in edges.iter().zip(&channels) {
                write_edge(tx, e, c)?;
            }
            Ok(())
        })
    }

    fn replace_methods(
        &self,
        nodes: &[MethodNode],
        uses: &[(PaperId, MethodUse)],
    ) -> PortResult<()> {
        self.write(|tx| {
            for t in ["node_name", "node_relation", "node_paper", "method_node", "method_use"] {
                tx.execute(&format!("DELETE FROM {t}"), [])?;
            }
            for n in nodes {
                write_node(tx, n)?;
            }
            for (p, u) in uses {
                tx.execute(
                    "INSERT OR REPLACE INTO method_use (paper, node, name_here, page, quote) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![p.to_string(), u.node, u.name_here, u.page, u.quote],
                )?;
            }
            Ok(())
        })
    }

    fn memo(&self, kind: &str, key: &str) -> PortResult<Option<String>> {
        self.read(|c| {
            c.query_row(
                "SELECT value FROM memo WHERE kind = ?1 AND key = ?2",
                [kind, key],
                |r| r.get(0),
            )
            .optional()
        })
    }

    fn put_memo(&self, kind: &str, key: &str, value: &str) -> PortResult<()> {
        self.write(|tx| {
            tx.execute(
                "INSERT OR REPLACE INTO memo (kind, key, value) VALUES (?1, ?2, ?3)",
                params![kind, key, value],
            )?;
            Ok(())
        })
    }
}

/// The installed packs: one folder per pack under `root`, each with a `manifest.toml`
/// (design §9.1). A folder without a readable manifest is not a pack.
pub struct PackFolder {
    root: PathBuf,
}

impl PackFolder {
    /// The packs under `root` (it need not exist yet).
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

#[derive(serde::Deserialize)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    pages: u64,
    #[serde(default)]
    paragraphs: u64,
}

fn folder_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => folder_bytes(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

impl PackShelf for PackFolder {
    fn packs(&self) -> PortResult<Vec<PackInfo>> {
        let entries = match std::fs::read_dir(&self.root) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(port(e)),
        };
        let mut packs = Vec::new();
        for entry in entries {
            let dir = entry.map_err(port)?.path();
            let Ok(text) = std::fs::read_to_string(dir.join("manifest.toml")) else {
                continue;
            };
            let Ok(m) = toml::from_str::<Manifest>(&text) else {
                continue;
            };
            packs.push(PackInfo {
                id: m.id,
                name: m.name,
                version: m.version,
                pages: m.pages,
                paragraphs: m.paragraphs,
                bytes: folder_bytes(&dir),
            });
        }
        packs.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(packs)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ep_connections_core::conformance;

    use super::*;

    #[test]
    fn store_tables_keep_the_tables_promises() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(
            conformance::tables(&StoreTables::open(d.path()).unwrap()),
            Ok(())
        );
        let e = tempfile::tempdir().unwrap();
        assert_eq!(
            conformance::replacing(&StoreTables::open(e.path()).unwrap()),
            Ok(())
        );
    }

    #[test]
    fn store_tables_survive_a_reopen() {
        let d = tempfile::tempdir().unwrap();
        {
            let t = StoreTables::open(d.path()).unwrap();
            conformance::tables(&t).unwrap();
        }
        let t = StoreTables::open(d.path()).unwrap();
        assert_eq!(t.edges().unwrap().len(), 2);
        assert_eq!(t.node_count().unwrap(), 1);
        assert_eq!(t.profiled().unwrap().len(), 2);
    }

    #[test]
    fn the_pack_folder_lists_packs_by_their_manifests() {
        let d = tempfile::tempdir().unwrap();
        let shelf = PackFolder::new(d.path().join("packs"));
        assert_eq!(
            conformance::shelf(&shelf, &[]),
            Ok(()),
            "no folder yet: no packs"
        );
        for p in conformance::sample_packs() {
            let dir = d.path().join("packs").join(&p.id);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("manifest.toml"),
                format!("id = \"{}\"\nname = \"{}\"\nversion = \"{}\"\npages = {}\nparagraphs = {}\nlicence = \"CC BY-SA 4.0\"\n", p.id, p.name, p.version, p.pages, p.paragraphs),
            )
            .unwrap();
            std::fs::write(dir.join("vectors.f16"), [0u8; 64]).unwrap();
        }
        // Not packs: a folder without a manifest, one with a broken manifest, a loose file.
        std::fs::create_dir_all(d.path().join("packs/partial")).unwrap();
        std::fs::create_dir_all(d.path().join("packs/broken")).unwrap();
        std::fs::write(d.path().join("packs/broken/manifest.toml"), "id = ").unwrap();
        std::fs::write(d.path().join("packs/readme.txt"), "x").unwrap();
        assert_eq!(
            conformance::shelf(&shelf, &conformance::sample_packs()),
            Ok(())
        );
        assert!(
            shelf.packs().unwrap().iter().all(|p| p.bytes >= 64),
            "sizes are what the files take"
        );
    }
}
