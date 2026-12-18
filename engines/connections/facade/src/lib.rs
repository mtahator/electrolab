//! The Connections engine on the bus (`engines/connections/CONTRACT.md`, design §16): profiles
//! (E3), cards (E4), the registry (E5), packs (E6), sources (E7), edges (E8) and explanations
//! (E9), over the engine's tables and the pack shelf.

mod discover;
mod gather;
mod link;
mod model;
mod sources;

use std::path::PathBuf;
use std::sync::{Arc, Weak};

use ep_bus::{Bus, CommandError, Cx, Envelope, Permission, RegisterError, Spec, Stability};
pub use ep_connections_contract as contract;
use ep_connections_contract::profile::{ProfileInfo, ProfileLibrary, ProfileRequest};
use ep_connections_contract::work::{
    CardRequest, DiscoverLinksQuery, DiscoverMore, DiscoverRequest, ExplainRequest, MapQuery,
    PackInstall, PackNearQuery, PackRemove, SourcesQuery, TraceRequest,
};
use ep_connections_contract::{
    Edge, EdgeQuery, GraphQuery, MethodNode, MethodQuery, MethodsQuery, RelatedQuery, Status,
    StatusQuery, commands as cmd, errors, events,
};
use ep_connections_core::graph::{self, BadInput};
use ep_connections_core::ports::{PackShelf, PortError, Tables};
use ep_connections_core::registry::Registry;
use ep_workspace_contract::ProjectInfo;
use parking_lot::{Mutex, RwLock};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// The folder of the engine's tables inside a project folder.
pub const FOLDER: &str = "connections";

/// Where the tables come from.
enum TablesFrom {
    /// Given (tests, a host with one store).
    Fixed(Arc<dyn Tables>),
    /// The open project's `connections/` folder, opened when needed.
    Project(Mutex<Option<(PathBuf, Arc<dyn Tables>)>>),
}

/// The engine: its tables, the installed packs and the last registry.
pub struct Connections {
    tables: TablesFrom,
    packs: Arc<dyn PackShelf>,
    bus: RwLock<Weak<Bus>>,
    registry: Mutex<Option<Arc<Registry>>>,
    /// One profiling or relinking at a time.
    work: tokio::sync::Mutex<()>,
}

pub(crate) fn failed(kind: &str, e: impl std::fmt::Display) -> CommandError {
    CommandError::failed(kind, e)
}

pub(crate) fn store_failed(e: PortError) -> CommandError {
    failed(errors::STORE, e)
}

fn bad_input(e: BadInput) -> CommandError {
    failed(errors::BAD_INPUT, e)
}

fn spec(name: &'static str, summary: &'static str, permission: Permission) -> Spec {
    Spec {
        name,
        summary,
        stability: Stability::Experimental,
        permission,
    }
}

impl Connections {
    /// The engine over these ports (tests, or a host with one store).
    #[must_use]
    pub fn new(tables: Arc<dyn Tables>, packs: Arc<dyn PackShelf>) -> Arc<Self> {
        Arc::new(Self {
            tables: TablesFrom::Fixed(tables),
            packs,
            bus: RwLock::new(Weak::new()),
            registry: Mutex::new(None),
            work: tokio::sync::Mutex::new(()),
        })
    }

    /// The engine for the hosts: its tables in the open project's `connections/` folder, the
    /// packs under `packs` (in the app's data folder, shared by all projects).
    #[must_use]
    pub fn for_projects(packs: impl Into<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            tables: TablesFrom::Project(Mutex::new(None)),
            packs: Arc::new(ep_connections_adapter_pack::Library::new(packs.into())),
            bus: RwLock::new(Weak::new()),
            registry: Mutex::new(None),
            work: tokio::sync::Mutex::new(()),
        })
    }

    pub(crate) fn bus(&self) -> Result<Arc<Bus>, CommandError> {
        self.bus
            .read()
            .upgrade()
            .ok_or_else(|| failed("io", "the bus is gone"))
    }

    /// Call another engine's command; cancelling `cx` cancels it too.
    pub(crate) async fn call<T: DeserializeOwned>(
        &self,
        cx: &Cx,
        command: &str,
        input: Value,
    ) -> Result<T, CommandError> {
        let bus = self.bus()?;
        let env = Envelope::new(command, input);
        let id = env.id;
        let v = tokio::select! {
            r = bus.call(env) => r?,
            () = cx.cancel.cancelled() => {
                bus.cancel(id);
                return Err(CommandError::Cancelled);
            }
        };
        serde_json::from_value(v).map_err(|e| failed("output", format!("{command}: {e}")))
    }

    pub(crate) fn publish(&self, cx: &Cx, kind: &str, data: Value) {
        if let Ok(bus) = self.bus() {
            bus.events().publish(kind, data, cx.clock.now_ms());
        }
    }

    /// The tables of the open project.
    pub(crate) async fn tables(&self, cx: &Cx) -> Result<Arc<dyn Tables>, CommandError> {
        match &self.tables {
            TablesFrom::Fixed(t) => Ok(Arc::clone(t)),
            TablesFrom::Project(slot) => {
                let p: Option<ProjectInfo> =
                    self.call(cx, "workspace.current", json!(null)).await?;
                let p = p.ok_or_else(|| failed(errors::NO_PROJECT, "open a library first"))?;
                let dir = PathBuf::from(&p.folder).join(FOLDER);
                let mut s = slot.lock();
                if let Some((d, t)) = s.as_ref()
                    && *d == dir
                {
                    return Ok(Arc::clone(t));
                }
                std::fs::create_dir_all(&dir).map_err(|e| failed(errors::STORE, e))?;
                let t: Arc<dyn Tables> = Arc::new(
                    ep_connections_adapter_store::StoreTables::open(&dir).map_err(store_failed)?,
                );
                *s = Some((dir, Arc::clone(&t)));
                // Another project: its own registry.
                *self.registry.lock() = None;
                Ok(t)
            }
        }
    }

    /// Put the engine's commands on the bus.
    ///
    /// # Errors
    /// A command is there already.
    #[allow(clippy::too_many_lines)] // one entry per command
    pub fn register(self: &Arc<Self>, bus: &Arc<Bus>) -> Result<(), RegisterError> {
        *self.bus.write() = Arc::downgrade(bus);
        macro_rules! reg {
            ($name:expr, $summary:expr, $perm:expr, |$me:ident, $cx:ident, $i:ident: $t:ty| $body:expr) => {{
                let me = Arc::clone(self);
                bus.register(spec($name, $summary, $perm), move |cx: Cx, i: $t| {
                    let $me = Arc::clone(&me);
                    async move {
                        let $cx = &cx;
                        let $i = i;
                        $body
                    }
                })?;
            }};
        }
        reg!(
            cmd::STATUS,
            "How far the connections are: papers profiled, edges, method nodes, packs",
            Permission::read(),
            |me, cx, i: StatusQuery| me.status(cx, &i).await
        );
        reg!(
            cmd::GRAPH,
            "Papers and the typed edges between them, strongest first",
            Permission::read(),
            |me, cx, i: GraphQuery| {
                me.fresh_edges(cx).await?;
                graph::graph(me.tables(cx).await?.edges().map_err(store_failed)?, &i)
                    .map_err(bad_input)
            }
        );
        reg!(
            cmd::RELATED,
            "The strongest connections of one paper",
            Permission::read(),
            |me, cx, i: RelatedQuery| {
                me.fresh_edges(cx).await?;
                graph::related(
                    me.tables(cx)
                        .await?
                        .edges_of(i.paper)
                        .map_err(store_failed)?,
                    i.paper,
                    i.limit,
                )
                .map_err(bad_input)
            }
        );
        reg!(
            cmd::EDGE,
            "One connection with its evidence",
            Permission::read(),
            |me, cx, i: EdgeQuery| me.edge(cx, &i.id).await
        );
        reg!(
            cmd::METHODS,
            "The methods a paper uses or names",
            Permission::read(),
            |me, cx, i: MethodsQuery| {
                me.tables(cx)
                    .await?
                    .method_uses(i.paper)
                    .map_err(store_failed)
            }
        );
        reg!(
            cmd::METHOD,
            "One method: its names in every field, relations and papers",
            Permission::read(),
            |me, cx, i: MethodQuery| me.method(cx, &i.node).await
        );
        reg!(
            cmd::PACKS,
            "The installed knowledge packs",
            Permission::read(),
            |me, _cx, _i: ()| me.packs.packs().map_err(store_failed)
        );
        reg!(
            cmd::PROFILE_PAPER,
            "Profile one paper (paragraphs, equations, methods, sources) and make the connections again",
            Permission::create(),
            |me, cx, i: ProfileRequest| me.profile_paper(cx, &i).await
        );
        reg!(
            cmd::PROFILE_LIBRARY,
            "Profile every paper of the open library, then make the connections again",
            Permission::create(),
            |me, cx, i: ProfileLibrary| me.profile_library(cx, &i).await
        );
        reg!(
            cmd::PACK_NEAR,
            "Wikipedia pages near a paper's method paragraphs, by meaning",
            Permission::read(),
            |me, cx, i: PackNearQuery| me.pack_near(cx, &i).await
        );
        reg!(
            cmd::PACK_INSTALL,
            "Install a built knowledge pack from a folder",
            Permission::create(),
            |me, cx, i: PackInstall| {
                let info = me
                    .packs
                    .install(&i.folder)
                    .map_err(|e| failed(errors::NO_PACK, e))?;
                me.relink_if_open(cx).await;
                Ok::<_, CommandError>(info)
            }
        );
        reg!(
            cmd::PACK_REMOVE,
            "Remove an installed knowledge pack",
            Permission::destructive(),
            |me, cx, i: PackRemove| {
                me.packs
                    .remove(&i.id)
                    .map_err(|e| failed(errors::NO_PACK, e))?;
                me.relink_if_open(cx).await;
                Ok::<_, CommandError>(())
            }
        );
        reg!(
            cmd::TRACE,
            "Read the sources cited where a paper names a method (network)",
            Permission::scholarly(),
            |me, cx, i: TraceRequest| me.trace(cx, &i).await
        );
        reg!(
            cmd::SOURCES,
            "The sources read for a paper's methods",
            Permission::read(),
            |me, cx, i: SourcesQuery| me.sources_of(cx, i.paper).await
        );
        reg!(
            cmd::CARD,
            "A method card of a paper's method sections or a Wikipedia page, made when needed",
            Permission::create(),
            |me, cx, i: CardRequest| me.card(cx, &i).await
        );
        reg!(
            cmd::EXPLAIN,
            "Check a connection against its quotes and explain it in one sentence",
            Permission::create(),
            |me, cx, i: ExplainRequest| me.explain(cx, &i).await
        );
        reg!(
            cmd::MAP,
            "The 3D map of a folder or of papers selected: places, fields, shared methods and equations",
            Permission::read(),
            |me, cx, i: MapQuery| me.library_map(cx, &i).await
        );
        reg!(
            cmd::DISCOVER,
            "Walk the references and citations of one paper, levels deep, and lay them out in 3D",
            Permission::scholarly(),
            |me, cx, i: DiscoverRequest| me.discover(cx, &i).await
        );
        reg!(
            cmd::DISCOVER_MORE,
            "Walk on from one work of a kept walk, levels deep, and add what is found to it",
            Permission::scholarly(),
            |me, cx, i: DiscoverMore| me.discover_more(cx, &i).await
        );
        reg!(
            cmd::DISCOVER_LINKS,
            "What each link of a kept walk is about: the phrase both works share",
            Permission::read(),
            |me, cx, i: DiscoverLinksQuery| me.discover_links(cx, &i).await
        );
        Ok(())
    }

    async fn status(&self, cx: &Cx, q: &StatusQuery) -> Result<Status, CommandError> {
        let t = self.tables(cx).await?;
        let profiled = t.profiled().map_err(store_failed)?;
        let edges = t.edges().map_err(store_failed)?;
        let (profiled, edges) = match &q.papers {
            None => (profiled.len(), edges.len()),
            Some(p) => (
                profiled.iter().filter(|x| p.contains(x)).count(),
                edges
                    .iter()
                    .filter(|e| p.contains(&e.a) || p.contains(&e.b))
                    .count(),
            ),
        };
        Ok(Status {
            profiled,
            edges,
            nodes: t.node_count().map_err(store_failed)?,
            packs: self.packs.packs().map_err(store_failed)?.len(),
        })
    }

    async fn edge(&self, cx: &Cx, id: &str) -> Result<Edge, CommandError> {
        self.tables(cx)
            .await?
            .edge(id)
            .map_err(store_failed)?
            .ok_or_else(|| failed(errors::NOT_FOUND, format!("no connection {id}")))
    }

    async fn method(&self, cx: &Cx, id: &str) -> Result<MethodNode, CommandError> {
        self.tables(cx)
            .await?
            .node(id)
            .map_err(store_failed)?
            .ok_or_else(|| failed(errors::NOT_FOUND, format!("no method {id}")))
    }

    /// Profile one paper and make the edges again.
    async fn profile_paper(
        &self,
        cx: &Cx,
        i: &ProfileRequest,
    ) -> Result<ProfileInfo, CommandError> {
        let _one = self.work.lock().await;
        let info = self.profile_one(cx, i.paper, i.force).await?;
        self.relink(cx).await?;
        Ok(info)
    }

    /// Profile the library (or some papers), then make the edges again once.
    async fn profile_library(
        &self,
        cx: &Cx,
        i: &ProfileLibrary,
    ) -> Result<Vec<ProfileInfo>, CommandError> {
        let _one = self.work.lock().await;
        let papers = if let Some(p) = &i.papers {
            p.clone()
        } else {
            let all: Vec<ep_workspace_contract::Paper> = self
                .call(
                    cx,
                    "workspace.list_papers",
                    json!({ "offset": 0, "sort": "added" }),
                )
                .await?;
            all.into_iter().map(|p| p.id).collect()
        };
        let mut out = Vec::new();
        let total = papers.len();
        for (n, p) in papers.into_iter().enumerate() {
            self.publish(
                cx,
                events::PROFILING,
                json!({ "done": n, "total": total, "paper": p }),
            );
            match self.profile_one(cx, p, i.force).await {
                Ok(info) => out.push(info),
                Err(CommandError::Cancelled) => return Err(CommandError::Cancelled),
                // A paper without text (a scan not read yet) is left out, not a failure.
                Err(_) => {}
            }
        }
        self.publish(
            cx,
            events::PROFILING,
            json!({ "done": total, "total": total }),
        );
        self.relink(cx).await?;
        Ok(out)
    }

    /// Make the edges again when a library is open (after a pack change).
    async fn relink_if_open(&self, cx: &Cx) {
        let _one = self.work.lock().await;
        *self.registry.lock() = None;
        let _ = self.relink(cx).await;
    }
}
