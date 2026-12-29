use crate::{Api, App, pdf};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json,
    body::Bytes,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocketUpgrade},
    },
    http::header,
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::{Mutex, RwLock, Semaphore, broadcast};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub(crate) id: Uuid,
    name: String,
    pub(crate) kind: String,
    modified: u64,
    rev: u64,
    size: usize,
    starred: bool,
    #[serde(default)]
    trashed: bool,
    #[serde(default)]
    template: Option<String>,
}
type Index = HashMap<Uuid, Entry>;
type Event = (Uuid, String);

pub struct Workspace {
    root: PathBuf,
    index: RwLock<Index>,
    rooms: Mutex<HashMap<Uuid, broadcast::Sender<Event>>>,
    pub limit: Arc<Semaphore>,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
impl Workspace {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        let path = root.join("index.json");
        let existing = path.try_exists()?;
        let mut space = Self {
            root,
            index: RwLock::new(if existing {
                serde_json::from_slice(&fs::read(&path)?)?
            } else {
                Index::new()
            }),
            rooms: Mutex::new(HashMap::new()),
            limit: Arc::new(Semaphore::new(4)),
        };
        if !existing {
            let mut index = Index::new();
            if std::env::var_os("JUSTRITE_EMPTY").is_none() {
                for (name, template, minutes) in [
                    ("Quarterly report.pdf", None, 5),
                    ("Product brainstorm", Some("brainstorm"), 32),
                    ("Brand guidelines.pdf", None, 125),
                    ("App wireframes", Some("wireframe"), 230),
                ] {
                    let bytes = if let Some(t) = template {
                        serde_json::to_vec(&serde_json::json!({"template":t}))?
                    } else {
                        pdf::sample(name)?
                    };
                    let kind = if template.is_some() { "board" } else { "pdf" };
                    let mut e = entry(name, kind, &bytes)?;
                    e.modified = now().saturating_sub(minutes * 60000);
                    e.template = template.map(String::from);
                    space.write(&e, &bytes)?;
                    index.insert(e.id, e);
                }
            }
            space.persist(&index)?;
            *space.index.get_mut() = index;
        }
        Ok(space)
    }
    fn file(&self, e: &Entry) -> PathBuf {
        self.root.join(format!("{}-{}.{}", e.id, e.rev, e.kind))
    }
    fn atomic(&self, dest: PathBuf, bytes: &[u8]) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(dest)?;
        Ok(())
    }
    fn write(&self, e: &Entry, bytes: &[u8]) -> Result<()> {
        self.atomic(self.file(e), bytes)
    }
    fn persist(&self, index: &Index) -> Result<()> {
        self.atomic(self.root.join("index.json"), &serde_json::to_vec(index)?)
    }
    async fn notify(&self, id: Uuid, rev: u64) {
        if let Some(room) = self.rooms.lock().await.get(&id) {
            let _ = room.send((Uuid::nil(), format!(r#"{{"type":"revision","rev":{rev}}}"#)));
        }
    }
}
fn validate(kind: &str, data: &[u8]) -> Result<()> {
    match kind {
        "pdf" => ensure!(data.starts_with(b"%PDF-"), "Expected a PDF file"),
        "board" => {
            let v: serde_json::Value = serde_json::from_slice(data)?;
            ensure!(
                v["elements"].is_array() || v["template"].is_string(),
                "Invalid board document"
            );
        }
        _ => bail!("Unsupported file type"),
    }
    Ok(())
}
fn title(name: &str) -> Result<String> {
    let s = name.trim();
    ensure!(
        !s.is_empty() && s.len() <= 240 && !s.chars().any(char::is_control),
        "Enter a file name up to 240 bytes."
    );
    Ok(s.into())
}
fn entry(name: &str, kind: &str, data: &[u8]) -> Result<Entry> {
    validate(kind, data)?;
    Ok(Entry {
        id: Uuid::new_v4(),
        name: title(name)?,
        kind: kind.into(),
        modified: now(),
        rev: 1,
        size: data.len(),
        starred: false,
        trashed: false,
        template: None,
    })
}
pub async fn list(State(ws): State<App>) -> Json<Vec<Entry>> {
    let mut entries: Vec<_> = ws.index.read().await.values().cloned().collect();
    entries.sort_by_key(|e| std::cmp::Reverse(e.modified));
    Json(entries)
}
#[derive(Deserialize)]
pub struct Create {
    name: String,
    kind: String,
}
pub async fn create(
    State(ws): State<App>,
    Query(params): Query<Create>,
    data: Bytes,
) -> Api<Json<Entry>> {
    Ok(Json(insert(&ws, &params.name, &params.kind, &data).await?))
}
pub async fn insert(ws: &App, name: &str, kind: &str, data: &[u8]) -> Result<Entry> {
    let e = entry(name, kind, data)?;
    ws.write(&e, data)?;
    let mut current = ws.index.write().await;
    let mut next = current.clone();
    next.insert(e.id, e.clone());
    ws.persist(&next)?;
    *current = next;
    Ok(e)
}
pub async fn read(State(ws): State<App>, Path(id): Path<Uuid>) -> Api<Response> {
    let files = ws.index.read().await;
    let e = files.get(&id).context("File not found")?;
    let data = tokio::fs::read(ws.file(e)).await?;
    let mime = if e.kind == "pdf" {
        "application/pdf"
    } else {
        "application/json"
    };
    Ok((
        [
            (header::CONTENT_TYPE.as_str(), mime),
            ("x-revision", &e.rev.to_string()),
        ],
        data,
    )
        .into_response())
}
#[derive(Deserialize)]
pub struct Revision {
    rev: u64,
}
pub async fn save(
    State(ws): State<App>,
    Path(id): Path<Uuid>,
    Query(q): Query<Revision>,
    data: Bytes,
) -> Api<Json<Entry>> {
    let mut current = ws.index.write().await;
    let mut index = current.clone();
    let e = index.get_mut(&id).context("File not found")?;
    validate(&e.kind, &data)?;
    if e.rev != q.rev {
        return Err(anyhow::anyhow!("Conflict: another editor saved changes.").into());
    }
    let prev = ws.file(e);
    e.rev += 1;
    e.modified = now();
    e.size = data.len();
    e.template = None;
    ws.write(e, &data)?;
    let updated = e.clone();
    ws.persist(&index)?;
    *current = index;
    drop(current);
    let _ = fs::remove_file(prev);
    ws.notify(id, updated.rev).await;
    Ok(Json(updated))
}
#[derive(Deserialize)]
pub struct Changes {
    name: Option<String>,
    starred: Option<bool>,
    trashed: Option<bool>,
}
pub async fn patch(
    State(ws): State<App>,
    Path(id): Path<Uuid>,
    Json(params): Json<Changes>,
) -> Api<Json<Entry>> {
    let mut current = ws.index.write().await;
    let mut index = current.clone();
    let e = index.get_mut(&id).context("File not found")?;
    if let Some(name) = params.name {
        e.name = title(&name)?;
        e.modified = now();
    }
    if let Some(on) = params.starred {
        e.starred = on;
    }
    if let Some(on) = params.trashed {
        e.trashed = on;
    }
    let updated = e.clone();
    ws.persist(&index)?;
    *current = index;
    Ok(Json(updated))
}
pub async fn delete(State(ws): State<App>, Path(id): Path<Uuid>) -> Api<Json<bool>> {
    let mut current = ws.index.write().await;
    let mut index = current.clone();
    let e = index.remove(&id).context("File not found")?;
    if !e.trashed {
        return Err(anyhow::anyhow!("Move the file to trash first.").into());
    }
    ws.persist(&index)?;
    *current = index;
    fs::remove_file(ws.file(&e))?;
    let _ = fs::remove_file(ws.root.join(format!("{id}.png")));
    Ok(Json(true))
}
pub async fn thumb(State(ws): State<App>, Path(id): Path<Uuid>) -> Api<Response> {
    let bytes = tokio::fs::read(ws.root.join(format!("{id}.png")))
        .await
        .context("File not found")?;
    Ok(([(header::CONTENT_TYPE, "image/png")], bytes).into_response())
}
pub async fn put_thumb(
    State(ws): State<App>,
    Path(id): Path<Uuid>,
    Query(q): Query<Revision>,
    data: Bytes,
) -> Api<Json<bool>> {
    let index = ws.index.read().await;
    if data.len() > 4_000_000 || !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(anyhow::anyhow!("Invalid PNG").into());
    }
    if index.get(&id).context("File not found")?.rev != q.rev {
        return Ok(Json(false));
    }
    ws.atomic(ws.root.join(format!("{id}.png")), &data)?;
    Ok(Json(true))
}

// Presence and cursors are ephemeral. Saved changes are announced by revision,
// so a reconnect can fetch the canonical scene even after missing an event.
pub async fn subscribe(
    State(ws): State<App>,
    Path(id): Path<Uuid>,
    upgrade: WebSocketUpgrade,
) -> Api<Response> {
    if !ws.index.read().await.contains_key(&id) {
        return Err(anyhow::anyhow!("File not found").into());
    }
    Ok(upgrade.max_message_size(16384).on_upgrade(move|socket|async move{
        let (mut sink,mut source)=socket.split();
        let client=Uuid::new_v4();
        let (tx,mut rx)={
            let mut rooms=ws.rooms.lock().await;
            let room=rooms.entry(id).or_insert_with(||broadcast::channel(256).0);
            (room.clone(),room.subscribe())
        };
        let rev=ws.index.read().await.get(&id).map(|e|e.rev).unwrap_or(0);
        let _=sink.send(Message::text(format!(r#"{{"type":"revision","rev":{rev}}}"#))).await;
        loop{
            tokio::select!{
                msg=source.next()=>match msg{
                    Some(Ok(Message::Text(v)))=>{
                        if let Ok(mut val)=serde_json::from_str::<serde_json::Value>(&v)
                            && matches!(val["type"].as_str(),Some("cursor"|"timer"|"reaction"|"hello"|"follow")){
                                val["peer"]=client.to_string().into();
                                let _=tx.send((client,val.to_string()));
                            }
                    },
                    Some(Ok(Message::Ping(_)|Message::Pong(_)))=>{},
                    _=>break,
                },
                out=rx.recv()=>match out{
                    Ok((sender,data)) if sender!=client=>if sink.send(Message::text(data)).await.is_err(){break},
                    Err(broadcast::error::RecvError::Lagged(_))=>break,
                    _=>{}
                }
            }
        }
        let _=tx.send((client,format!(r#"{{"type":"leave","peer":"{client}"}}"#)));
        let mut rooms=ws.rooms.lock().await;
        drop(rx);if tx.receiver_count()==0{rooms.remove(&id);}
    }))
}
