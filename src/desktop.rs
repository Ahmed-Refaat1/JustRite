//! The Windows shell owns the workspace, the local HTTP service, and the WebView2 profile.
use crate::{App, Workspace, pdf, router, tools, workspace};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use std::{
    env, fs,
    io::Read,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::Arc,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::{Icon, WindowBuilder},
};
use tokio::net::TcpListener;
use uuid::Uuid;
use windows_sys::Win32::UI::{
    Controls::Dialogs::{
        GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
    },
    WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
fn error(text: &str) {
    // Windows reads both null-terminated strings synchronously.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("JustRite").as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
fn choose_destination(hwnd: isize, path: &mut PathBuf) -> bool {
    let mut buffer = vec![0u16; 32768];
    let name = path.file_name().unwrap_or_default();
    for (dest, unit) in buffer.iter_mut().zip(name.encode_wide().take(1024)) {
        *dest = unit;
    }
    let ext = wide(path.extension().and_then(|s| s.to_str()).unwrap_or(""));
    let filter = wide("All files\0*.*\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd as _,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_PATHMUSTEXIST | OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // The backing buffers and the owner window live for the entire modal call.
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        return false;
    }
    let n = buffer.iter().position(|&u| u == 0).unwrap_or(buffer.len());
    *path = std::ffi::OsString::from_wide(&buffer[..n]).into();
    path.is_absolute()
}

#[derive(Clone)]
struct Session {
    host: String,
    key: String,
}
impl Session {
    fn origin(&self) -> String {
        format!("http://{}/", self.host)
    }
}
// Even on loopback, only the window launched by this process may use the API.
// The native navigation supplies the initial key without putting it in a URL.
async fn authorize(State(auth): State<Session>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    if !headers
        .get(header::HOST)
        .is_some_and(|v| v == auth.host.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie = format!("justrite={}", auth.key);
    let first = req.uri().path() == "/"
        && headers
            .get("x-justrite-session")
            .is_some_and(|v| v == auth.key.as_str());
    if !first
        && !headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.split(';').any(|p| p.trim() == cookie))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    if first {
        response.headers_mut().insert(
            header::SET_COOKIE,
            HeaderValue::from_str(&format!("{cookie}; HttpOnly; SameSite=Strict; Path=/")).unwrap(),
        );
    }
    response
}
async fn start_service(ws: App, assets: PathBuf, diagnostic: bool) -> Result<Session> {
    ensure!(
        assets.join("index.html").is_file(),
        "JustRite application files are missing. Reinstall JustRite or extract the entire portable ZIP."
    );
    let socket = match TcpListener::bind(("127.0.0.1", if diagnostic { 0 } else { 43829 })).await {
        Ok(s) => s,
        Err(_) => TcpListener::bind(("127.0.0.1", 0)).await?,
    };
    let session = Session {
        host: socket.local_addr()?.to_string(),
        key: Uuid::new_v4().to_string(),
    };
    let app: Router =
        router(ws, assets, None).layer(middleware::from_fn_with_state(session.clone(), authorize));
    tokio::spawn(async move {
        if let Err(e) = axum::serve(socket, app).await {
            error(&format!("JustRite could not continue. {e}"));
        }
    });
    Ok(session)
}

enum Signal {
    Open(Option<String>),
    Error(String),
    Close,
}
async fn import(ws: &App, path: &Path) -> Result<String> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (kind, name) = match extension.as_str() {
        "pdf" => ("pdf", path.file_name()),
        "excalidraw" | "justrite" => ("board", path.file_stem()),
        _ => bail!("Choose a PDF or an Excalidraw board."),
    };
    ensure!(
        path.is_absolute() && path.is_file(),
        "The selected file could not be found."
    );
    let name = name.context("File name missing")?.to_string_lossy();
    let mut bytes = Vec::new();
    const MAX: u64 = 128 * 1024 * 1024;
    fs::File::open(path)?
        .take(MAX + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX, "The file exceeds 128 MB.");
    let e = workspace::insert(ws, &name, kind, &bytes).await?;
    Ok(format!("#{}/{}", e.kind, e.id))
}

// One writer per profile. Subsequent Explorer launches send paths through
// the same user's private inbox, with an atomic rename to publish each request.
fn forward(inbox: &Path, path: Option<&Path>) -> Result<()> {
    let mut item = tempfile::NamedTempFile::new_in(inbox)?;
    serde_json::to_writer(item.as_file_mut(), &path)?;
    item.persist(inbox.join(format!("{}.json", Uuid::new_v4())))?;
    Ok(())
}
async fn receive(inbox: PathBuf, ws: App, proxy: EventLoopProxy<Signal>) {
    loop {
        if let Ok(list) = fs::read_dir(&inbox) {
            for item in list.flatten() {
                let file = item.path();
                if file.extension().is_none_or(|s| s != "json") {
                    continue;
                }
                let Ok(bytes) = fs::read(&file) else {
                    continue;
                };
                if fs::remove_file(file).is_err() {
                    continue;
                }
                let signal = match serde_json::from_slice::<Option<PathBuf>>(&bytes) {
                    Ok(Some(path)) => match import(&ws, &path).await {
                        Ok(route) => Signal::Open(Some(route)),
                        Err(e) => Signal::Error(e.to_string()),
                    },
                    Ok(None) => Signal::Open(None),
                    Err(_) => continue,
                };
                if proxy.send_event(signal).is_err() {
                    return;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
}

pub fn main() {
    let diagnostic = env::args_os().nth(1).is_some_and(|v| v == "--self-test");
    let result = launch(diagnostic);
    if diagnostic {
        let report=match &result {
            Ok(())=>"PASS - workspace, loopback access control, web assets, import, merge, compression, text and image extraction, orientation and English OCR.".to_string(),
            Err(e)=>format!("FAIL - {e:#}"),
        };
        let _ = fs::write(env::temp_dir().join("JustRite-diagnostics.txt"), &report);
        println!("{report}");
        std::process::exit(if result.is_ok() { 0 } else { 1 });
    } else if let Err(e) = result {
        error(&format!("{e:#}"));
        std::process::exit(1);
    }
}

fn launch(diagnostic: bool) -> Result<()> {
    let exe = env::current_exe()?;
    let assets = exe
        .parent()
        .context("Cannot locate JustRite")?
        .join("web/dist");
    let rt = tokio::runtime::Runtime::new()?;
    if diagnostic {
        return rt.block_on(self_test(assets));
    }
    let base = PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA not found")?)
        .join("JustRite");
    let inbox = base.join("Inbox");
    fs::create_dir_all(&inbox)?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .read(true)
        .create(true)
        .truncate(false)
        .open(base.join("instance.lock"))?;
    let path = env::args_os().nth(1).map(std::path::absolute).transpose()?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return forward(&inbox, path.as_deref()),
        Err(fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    wry::webview_version().context("JustRite needs Microsoft Edge WebView2. Install the Evergreen Runtime from https://developer.microsoft.com/microsoft-edge/webview2/ and reopen JustRite.")?;
    let ws = Arc::new(Workspace::open(base.join("Workspace"))?);
    let session = rt.block_on(start_service(ws.clone(), assets, false))?;
    let events = EventLoopBuilder::<Signal>::with_user_event().build();
    let icon = image::load_from_memory(include_bytes!("../desktop/justrite.png"))?.into_rgba8();
    let icon = Icon::from_rgba(icon.into_raw(), 256, 256)?;
    let window = WindowBuilder::new()
        .with_title("JustRite")
        .with_inner_size(LogicalSize::new(1240., 800.))
        .with_min_inner_size(LogicalSize::new(720., 500.))
        .with_maximized(true)
        .with_drag_and_drop(false)
        .with_window_icon(Some(icon))
        .build(&events)?;
    let hwnd = window.hwnd();
    let mut profile = WebContext::new(Some(base.join("WebView2")));
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("x-justrite-session", HeaderValue::from_str(&session.key)?);
    let origin = session.origin();
    let ready = std::cell::Cell::new(Some((inbox.clone(), ws, events.create_proxy())));
    if let Some(file) = path {
        forward(&inbox, Some(&file))?;
    }
    let proxy = events.create_proxy();
    let handle = rt.handle().clone();
    let webview = WebViewBuilder::new_with_web_context(&mut profile)
        .with_url_and_headers(origin.clone(), headers)
        .with_initialization_script(
            "Object.defineProperty(window, '__JUSTRITE_DESKTOP__', {value: true});",
        )
        .with_ipc_handler(move |req| match req.body().as_str() {
            "ready" => {
                if let Some((inbox, ws, proxy)) = ready.take() {
                    handle.spawn(receive(inbox, ws, proxy));
                }
            }
            "close" => {
                let _ = proxy.send_event(Signal::Close);
            }
            _ => {}
        })
        .with_navigation_handler(move |url| url.starts_with(&origin))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(move |_, dest| choose_destination(hwnd, dest))
        .with_browser_accelerator_keys(false)
        .with_devtools(false)
        .build(&window)?;
    events.run(move |event,_,flow|{
        let _lifetime=(&lock,&rt,&profile);
        *flow=ControlFlow::Wait;
        match event {
            Event::WindowEvent{event:WindowEvent::CloseRequested,..}=>{
                if webview.evaluate_script("if(window.dispatchEvent(new Event('jr-navigate',{cancelable:true}))) window.ipc.postMessage('close')").is_err(){
                    *flow=ControlFlow::Exit;
                }
            }
            Event::UserEvent(Signal::Close)=>*flow=ControlFlow::Exit,
            Event::UserEvent(Signal::Open(route))=>{
                window.set_minimized(false);
                window.set_focus();
                if let Some(route)=route {
                    // Only a validated kind and generated UUID reach this expression.
                    let _=webview.evaluate_script(&format!("location.hash = '{route}'"));
                }
            }
            Event::UserEvent(Signal::Error(message))=>error(&message),
            _=>{}
        }
    });
}

// Runs from either a portable folder or an installed copy. No desktop or
// real profile is needed, so CI can exercise the actual packaged executable.
async fn self_test(assets: PathBuf) -> Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let tmp = tempfile::tempdir()?;
    let ws = Arc::new(Workspace::open(tmp.path().join("Workspace"))?);
    let session = start_service(ws.clone(), assets, true).await?;
    async fn get(session: &Session, path: &str, extra: &str) -> Result<String> {
        let mut s = tokio::net::TcpStream::connect(&session.host).await?;
        s.write_all(
            format!(
                "GET /{path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{extra}\r\n",
                session.host
            )
            .as_bytes(),
        )
        .await?;
        let mut reply = vec![];
        s.read_to_end(&mut reply).await?;
        Ok(String::from_utf8_lossy(&reply).into_owned())
    }
    ensure!(
        get(&session, "api/files", "")
            .await?
            .starts_with("HTTP/1.1 403"),
        "Unguarded API"
    );
    let index = get(
        &session,
        "",
        &format!("x-justrite-session: {}\r\n", session.key),
    )
    .await?;
    ensure!(
        index.starts_with("HTTP/1.1 200")
            && index.contains("JustRite")
            && index.contains(&format!("justrite={}", session.key)),
        "Could not start the desktop interface"
    );
    let cookie = format!("Cookie: justrite={}\r\n", session.key);
    ensure!(
        get(&session, "api/health", &cookie)
            .await?
            .ends_with("JustRite"),
        "Cookie authentication failed"
    );
    let sample = pdf::sample("JustRite.pdf")?;
    let file = tmp.path().join("JustRite test.pdf");
    fs::write(&file, &sample)?;
    let route = import(&ws, &file).await?;
    ensure!(route.starts_with("#pdf/"), "Failed to import");
    let board = tmp.path().join("Example.excalidraw");
    fs::write(&board, br#"{"elements":[]}"#)?;
    ensure!(
        import(&ws, &board).await?.starts_with("#board/"),
        "Failed to open board"
    );
    ensure!(
        get(&session, "api/files", &cookie)
            .await?
            .contains("JustRite test.pdf"),
        "File index failed"
    );
    let process = |steps: &str, inputs: usize| -> Result<Vec<u8>> {
        let mut job = tools::Job::new()?;
        for _ in 0..inputs {
            job.add("JustRite.pdf", &sample)?;
        }
        job.steps = serde_json::from_str(steps)?;
        Ok(job.run()?.bytes)
    };
    let merged = process(r#"[{"op":"merge"},{"op":"compress"}]"#, 2)?;
    ensure!(
        lopdf::Document::load_mem(&merged)?.get_pages().len()
            == 2 * lopdf::Document::load_mem(&sample)?.get_pages().len(),
        "Wrong page count"
    );
    ensure!(
        !process(r#"[{"op":"text"}]"#, 1)?.is_empty(),
        "Text extraction failed"
    );
    ensure!(
        !process(r#"[{"op":"png","options":{"pixels":500}}]"#, 1)?.is_empty(),
        "Rendering failed"
    );
    ensure!(
        !process(r#"[{"op":"autoRotate"},{"op":"ocr"},{"op":"text"}]"#, 1)?.is_empty(),
        "OCR failed"
    );
    Ok(())
}
