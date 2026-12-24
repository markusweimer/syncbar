use crate::{
    api::{client::ApiClient, events as api_events, models::*},
    daemon::{
        config as daemon_config,
        process::{DaemonProcess, DaemonStatus, find_binary},
    },
    instance::Instance,
    tray::{self, StatusColor, TrayEvent},
    ui::{self, dashboard},
};
use iced::{event, window, Element, Subscription, Task};
use std::collections::HashSet;
use std::sync::Arc;
use tracing::{error, info, warn};

// ── State ────────────────────────────────────────────────────────────────────

pub struct State {
    pub instance: Instance,
    pub api_client: Option<Arc<ApiClient>>,
    pub connected: bool,
    pub version: Option<String>,
    pub my_device_id: Option<String>,
    pub folders: Vec<FolderState>,
    pub devices: Vec<DeviceState>,
    pub daemon: Option<DaemonProcess>,
    pub daemon_running_status: DaemonStatus,
    pub window_visible: bool,
    // Set on first window event; used for show/hide operations
    pub main_window_id: Option<window::Id>,
    // When true, the next WindowOpened event calls gain_focus on that window
    pub focus_on_next_open: bool,
    // Tray handle must stay alive for the duration of the app
    pub _tray: Option<tray::TrayHandle>,
    pub tray_status: StatusColor,
    pub gui_url: Option<String>,
    // Device info window
    pub device_info_window: Option<window::Id>,
    // Folder edit window (add or edit)
    pub folder_edit_window: Option<window::Id>,
    pub folder_edit: Option<FolderEditState>,
    pub uptime_secs: u64,
    pub download_total: u64,
    pub upload_total: u64,
    pub listeners_active: usize,
    pub listeners_total: usize,
    pub discovery_enabled: bool,
    pub discovery_active: usize,
    pub discovery_total: usize,
}

#[derive(Clone, Debug)]
pub struct FolderState {
    pub config: FolderConfig,
    pub status: Option<DBStatus>,
}

#[derive(Clone, Debug)]
pub struct DeviceState {
    pub config: DeviceConfig,
    pub connected: bool,
}

#[derive(Debug)]
pub struct FolderEditState {
    pub is_new: bool,
    pub id: String,
    pub label: String,
    pub path: String,
    pub folder_type: String,
    pub paused: bool,
    pub fs_watcher_enabled: bool,
    pub rescan_interval_s: String,
    pub selected_device_ids: HashSet<String>,
    pub confirm_delete: bool,
    pub error: Option<String>,
}

impl FolderEditState {
    pub fn new() -> Self {
        Self {
            is_new: true,
            id: generate_folder_id(),
            label: String::new(),
            path: String::new(),
            folder_type: "sendreceive".to_string(),
            paused: false,
            fs_watcher_enabled: true,
            rescan_interval_s: "3600".to_string(),
            selected_device_ids: HashSet::new(),
            confirm_delete: false,
            error: None,
        }
    }

    pub fn from_config(config: &FolderConfig) -> Self {
        Self {
            is_new: false,
            id: config.id.clone(),
            label: config.label.clone(),
            path: config.path.clone(),
            folder_type: config.folder_type.clone(),
            paused: config.paused,
            fs_watcher_enabled: config.fs_watcher_enabled,
            rescan_interval_s: config.rescan_interval_s.to_string(),
            selected_device_ids: config.devices.iter().map(|d| d.device_id.clone()).collect(),
            confirm_delete: false,
            error: None,
        }
    }

    pub fn to_folder_config(&self) -> FolderConfig {
        FolderConfig {
            id: self.id.clone(),
            label: self.label.clone(),
            path: self.path.clone(),
            folder_type: self.folder_type.clone(),
            devices: self.selected_device_ids.iter()
                .map(|id| FolderDeviceConfig { device_id: id.clone() })
                .collect(),
            paused: self.paused,
            fs_watcher_enabled: self.fs_watcher_enabled,
            rescan_interval_s: self.rescan_interval_s.parse().unwrap_or(3600),
        }
    }
}

fn generate_folder_id() -> String {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    let chars: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let part = |start: usize| -> String {
        (0..5).map(|i| chars[bytes[start + i] as usize % chars.len()] as char).collect()
    };
    format!("{}-{}", part(0), part(5))
}

// ── Message ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Message {
    StartDaemon,
    SpawnDaemon,
    ConnectApi,
    ApiClientReady(Arc<ApiClient>, String),

    ConfigLoaded(Box<SystemConfig>),
    StatusLoaded(Box<SystemStatus>),
    VersionLoaded(Box<SystemVersion>),
    ConnectionsLoaded(Box<SystemConnections>),
    FolderStatusLoaded(String, Box<DBStatus>),

    SyncthingEvents(Vec<SyncthingEvent>),
    ConnectionLost,

    // Tray
    TrayShowWindow,
    TrayOpenWebUi,
    TrayPauseAll,
    TrayResumeAll,
    TrayRescanAll,
    TrayRestart,
    TrayQuit,

    // Dashboard buttons
    PauseAll,
    ResumeAll,
    RescanAll,
    Restart,
    OpenFolder(String),
    OpenWebUi,
    CopyToClipboard(String),

    WindowOpened(window::Id),
    WindowCloseRequested(window::Id),
    OpenDeviceInfo,
    DeviceInfoWindowOpened(window::Id),
    DoExit,

    // Folder CRUD
    OpenAddFolder,
    OpenEditFolder(String),
    FolderEditWindowOpened(window::Id),
    FolderEditLabelChanged(String),
    FolderEditIdChanged(String),
    FolderEditPathChanged(String),
    FolderEditTypeChanged(String),
    FolderEditPausedToggled,
    FolderEditWatcherToggled,
    FolderEditRescanChanged(String),
    FolderEditDeviceToggled(String),
    FolderEditSave,
    FolderSaved,
    FolderSaveError(String),
    FolderEditDelete,
    FolderEditConfirmDelete,
    FolderEditCancelDelete,
    FolderDeleted,
    FolderDeleteError(String),
    FolderEditCancel,

    ApiError(String),
    Noop,
}

impl Message {
    pub fn from_tray(e: TrayEvent) -> Self {
        match e {
            TrayEvent::ShowWindow => Self::TrayShowWindow,
            TrayEvent::OpenWebUi => Self::TrayOpenWebUi,
            TrayEvent::OpenFolder(path) => Self::OpenFolder(path),
            TrayEvent::PauseAll => Self::TrayPauseAll,
            TrayEvent::ResumeAll => Self::TrayResumeAll,
            TrayEvent::RescanAll => Self::TrayRescanAll,
            TrayEvent::Restart => Self::TrayRestart,
            TrayEvent::Quit => Self::TrayQuit,
        }
    }
}

// ── Init ─────────────────────────────────────────────────────────────────────

pub fn init() -> (State, Task<Message>) {
    let instance = Instance::local_default();
    let tray_icon = tray::init();

    let state = State {
        instance,
        api_client: None,
        connected: false,
        version: None,
        my_device_id: None,
        folders: Vec::new(),
        devices: Vec::new(),
        daemon: None,
        daemon_running_status: DaemonStatus::NotStarted,
        window_visible: false,
        main_window_id: None,
        focus_on_next_open: false,
        _tray: Some(tray_icon),
        tray_status: StatusColor::Disconnected,
        gui_url: None,
        device_info_window: None,
        folder_edit_window: None,
        folder_edit: None,
        uptime_secs: 0,
        download_total: 0,
        upload_total: 0,
        listeners_active: 0,
        listeners_total: 0,
        discovery_enabled: false,
        discovery_active: 0,
        discovery_total: 0,
    };

    (state, Task::done(Message::StartDaemon))
}

// ── Update ───────────────────────────────────────────────────────────────────

pub fn update(state: &mut State, message: Message) -> Task<Message> {
    match message {
        Message::StartDaemon => {
            // Check if syncthing is already running before spawning our own.
            // This lets the app coexist with syncthing-macos during development.
            let config_dir = state.instance.config_dir().clone();
            Task::perform(
                async move {
                    let cfg = daemon_config::read_config(&config_dir)?;
                    let client = ApiClient::new(&cfg.gui_url(), &cfg.api_key)?;
                    client.ping().await
                },
                |r| {
                    if r.is_ok() {
                        info!("Existing syncthing instance detected, skipping spawn");
                        Message::ConnectApi
                    } else {
                        Message::SpawnDaemon
                    }
                },
            )
        }

        Message::SpawnDaemon => {
            match find_binary() {
                Some(binary) => {
                    info!("Spawning syncthing from {}", binary.display());
                    let config_dir = state.instance.config_dir().clone();
                    state.daemon = Some(DaemonProcess::new(binary, config_dir));
                    // Give the daemon a moment to start, then connect
                    Task::perform(
                        async {
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        },
                        |_| Message::ConnectApi,
                    )
                }
                None => {
                    error!("syncthing binary not found on PATH or bundled location");
                    state.daemon_running_status =
                        DaemonStatus::Failed("syncthing binary not found".to_string());
                    Task::none()
                }
            }
        }

        Message::ConnectApi => {
            let config_dir = state.instance.config_dir().clone();
            Task::perform(
                async move {
                    let cfg = daemon_config::read_config(&config_dir)?;
                    let url = cfg.gui_url();
                    let client = ApiClient::new(&url, &cfg.api_key)?;
                    // Poll until syncthing answers (up to 30 s)
                    for _ in 0..30 {
                        if client.ping().await.is_ok() {
                            return Ok((Arc::new(client), url));
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                    anyhow::bail!("timed out waiting for syncthing API")
                },
                |r: anyhow::Result<(Arc<ApiClient>, String)>| match r {
                    Ok((c, url)) => Message::ApiClientReady(c, url),
                    Err(e) => Message::ApiError(e.to_string()),
                },
            )
        }

        Message::ApiClientReady(client, url) => {
            info!("Connected to syncthing API");
            state.api_client = Some(client.clone());
            state.connected = true;
            state.gui_url = Some(url);
            update_tray_icon(state);
            Task::batch([
                load_config(client.clone()),
                load_status(client.clone()),
                load_version(client.clone()),
                load_connections(client),
            ])
        }

        Message::ConfigLoaded(config) => {
            state.folders = config
                .folders
                .iter()
                .map(|f| FolderState {
                    config: f.clone(),
                    status: None,
                })
                .collect();

            // Filter out this device from the device list
            state.devices = config
                .devices
                .iter()
                .filter(|d| {
                    state
                        .my_device_id
                        .as_deref()
                        .map(|id| d.device_id != id)
                        .unwrap_or(true)
                })
                .map(|d| DeviceState {
                    config: d.clone(),
                    connected: false,
                })
                .collect();

            // Update tray folder menu.
            let folder_menu_items: Vec<(String, String)> = state
                .folders
                .iter()
                .map(|f| {
                    let label = if f.config.label.is_empty() {
                        f.config.id.clone()
                    } else {
                        f.config.label.clone()
                    };
                    (label, f.config.path.clone())
                })
                .collect();
            tray::set_folders(&folder_menu_items);

            // Load per-folder DB status and refresh connections.
            // Connections are refreshed here because ConfigLoaded races with
            // ConnectionsLoaded on startup — connections often arrives first
            // when state.devices is still empty, making it a no-op.
            if let Some(client) = state.api_client.clone() {
                let mut tasks: Vec<Task<Message>> = state
                    .folders
                    .iter()
                    .map(|f| {
                        let id = f.config.id.clone();
                        let c = client.clone();
                        Task::perform(
                            async move { c.get_db_status(&id).await.map(|s| (id, s)) },
                            |r| match r {
                                Ok((id, s)) => Message::FolderStatusLoaded(id, Box::new(s)),
                                Err(e) => Message::ApiError(e.to_string()),
                            },
                        )
                    })
                    .collect();
                tasks.push(load_connections(client));
                Task::batch(tasks)
            } else {
                Task::none()
            }
        }

        Message::StatusLoaded(status) => {
            state.my_device_id = Some(status.my_id.clone());
            state.devices.retain(|d| d.config.device_id != status.my_id);
            state.uptime_secs = status.uptime;
            state.listeners_total = status.connection_service_status.len();
            state.listeners_active = status.connection_service_status.values()
                .filter(|e| e.error.is_none()).count();
            state.discovery_enabled = status.discovery_enabled;
            state.discovery_total = status.discovery_status.len();
            state.discovery_active = status.discovery_status.values()
                .filter(|e| e.error.is_none()).count();
            Task::none()
        }

        Message::VersionLoaded(v) => {
            state.version = Some(v.version.clone());
            Task::none()
        }

        Message::ConnectionsLoaded(conns) => {
            for device in &mut state.devices {
                device.connected = conns
                    .connections
                    .get(&device.config.device_id)
                    .map(|c| c.connected)
                    .unwrap_or(false);
            }
            state.download_total = conns.total.in_bytes_total;
            state.upload_total = conns.total.out_bytes_total;
            Task::none()
        }

        Message::FolderStatusLoaded(folder_id, status) => {
            if let Some(f) = state.folders.iter_mut().find(|f| f.config.id == folder_id) {
                f.status = Some(*status);
            }
            update_tray_icon(state);
            Task::none()
        }

        Message::SyncthingEvents(events) => {
            if events.is_empty() {
                return Task::none();
            }
            let client = match state.api_client.clone() {
                Some(c) => c,
                None => return Task::none(),
            };

            let needs_config = events.iter().any(|e| e.event_type == "ConfigSaved");
            let needs_conns = events.iter().any(|e| {
                matches!(
                    e.event_type.as_str(),
                    "DeviceConnected" | "DeviceDisconnected"
                )
            });
            let folder_refresh: Vec<String> = events
                .iter()
                .filter(|e| {
                    matches!(
                        e.event_type.as_str(),
                        "FolderSummary" | "StateChanged" | "FolderScanProgress"
                    )
                })
                .filter_map(|e| {
                    e.data
                        .get("folder")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                })
                .collect();

            let mut tasks = Vec::new();
            if needs_config {
                tasks.push(load_config(client.clone()));
            }
            if needs_conns {
                tasks.push(load_connections(client.clone()));
            }
            for id in folder_refresh {
                let c = client.clone();
                let fid = id.clone();
                tasks.push(Task::perform(
                    async move { c.get_db_status(&fid).await.map(|s| (fid, s)) },
                    |r| match r {
                        Ok((id, s)) => Message::FolderStatusLoaded(id, Box::new(s)),
                        Err(e) => Message::ApiError(e.to_string()),
                    },
                ));
            }
            Task::batch(tasks)
        }

        Message::ConnectionLost => {
            warn!("Lost connection to syncthing, retrying in 5s");
            state.connected = false;
            update_tray_icon(state);
            Task::perform(
                async { tokio::time::sleep(std::time::Duration::from_secs(5)).await },
                |_| Message::ConnectApi,
            )
        }

        Message::PauseAll | Message::TrayPauseAll => Task::batch([
            api_fire(state.api_client.clone(), |c| async move { c.pause_all().await }),
            show_window(state.main_window_id),
        ]),

        Message::ResumeAll | Message::TrayResumeAll => Task::batch([
            api_fire(state.api_client.clone(), |c| async move { c.resume_all().await }),
            show_window(state.main_window_id),
        ]),

        Message::RescanAll | Message::TrayRescanAll => Task::batch([
            api_fire(state.api_client.clone(), |c| async move { c.scan_all().await }),
            show_window(state.main_window_id),
        ]),

        Message::Restart | Message::TrayRestart => {
            state.connected = false;
            let client = state.api_client.take();
            let api_task = if let Some(c) = client {
                Task::perform(async move { c.restart().await }, |_| Message::ConnectApi)
            } else {
                Task::none()
            };
            Task::batch([api_task, show_window(state.main_window_id)])
        }

        Message::OpenFolder(path) => {
            #[cfg(target_os = "macos")]
            std::process::Command::new("open").arg(&path).spawn().ok();
            #[cfg(target_os = "linux")]
            std::process::Command::new("xdg-open").arg(&path).spawn().ok();
            Task::none()
        }

        Message::CopyToClipboard(s) => iced::clipboard::write(s),

        Message::OpenWebUi | Message::TrayOpenWebUi => {
            if let Some(url) = &state.gui_url {
                let url = url.clone();
                #[cfg(target_os = "macos")]
                std::process::Command::new("open").arg(&url).spawn().ok();
                #[cfg(target_os = "linux")]
                std::process::Command::new("xdg-open").arg(&url).spawn().ok();
            }
            Task::none()
        }

        Message::OpenDeviceInfo => {
            if let Some(id) = state.device_info_window {
                Task::batch([
                    window::set_mode(id, window::Mode::Windowed),
                    window::gain_focus(id),
                ])
            } else {
                let (id, task) = window::open(window::Settings {
                    size: iced::Size::new(320.0, 380.0),
                    resizable: false,
                    exit_on_close_request: false,
                    ..Default::default()
                });
                state.device_info_window = Some(id);
                task.map(Message::DeviceInfoWindowOpened)
            }
        }

        Message::DeviceInfoWindowOpened(_id) => Task::none(),

        Message::WindowOpened(id) => {
            state.main_window_id.get_or_insert(id);
            if std::mem::take(&mut state.focus_on_next_open) {
                // Activate here, not before window::open — the window must
                // exist before makeKeyAndOrderFront has any effect.
                #[cfg(target_os = "macos")]
                activate_app();
                window::gain_focus(id)
            } else {
                Task::none()
            }
        }

        Message::TrayShowWindow => {
            state.window_visible = true;
            #[cfg(target_os = "macos")]
            activate_app();
            if let Some(id) = state.main_window_id {
                // change_mode(Windowed) calls set_visible(true) → makeKeyAndOrderFront.
                // gain_focus is a belt-and-suspenders second call to the same thing.
                Task::batch([
                    window::set_mode(id, window::Mode::Windowed),
                    window::gain_focus(id),
                ])
            } else {
                // Fallback: shouldn't happen with exit_on_close_request:false,
                // but handle gracefully.
                state.focus_on_next_open = true;
                let (id, task) = window::open(window::Settings {
                    size: iced::Size::new(480.0, 600.0),
                    min_size: Some(iced::Size::new(360.0, 400.0)),
                    exit_on_close_request: false,
                    ..Default::default()
                });
                state.main_window_id = Some(id);
                task.map(Message::WindowOpened)
            }
        }

        Message::WindowCloseRequested(id) => {
            if Some(id) == state.device_info_window || Some(id) == state.folder_edit_window {
                window::set_mode(id, window::Mode::Hidden)
            } else {
                state.window_visible = false;
                window::set_mode(id, window::Mode::Hidden)
            }
        }

        Message::TrayQuit => {
            if state.daemon.is_none() {
                // Attached to an external syncthing we don't own; just exit.
                std::process::exit(0);
            }
            // Stop the restart loop so syncthing isn't respawned after shutdown.
            if let Some(daemon) = &state.daemon {
                daemon.prevent_restart();
            }
            // Ask syncthing to shut down via its REST API (most reliable).
            // Fall through to DoExit which SIGTERMs any surviving process.
            let client = state.api_client.clone();
            Task::perform(
                async move {
                    if let Some(c) = client {
                        let _ = tokio::time::timeout(
                            std::time::Duration::from_secs(3),
                            c.shutdown(),
                        )
                        .await;
                    }
                },
                |_| Message::DoExit,
            )
        }

        Message::DoExit => {
            // SIGTERM fallback: covers the case where the API call failed or
            // syncthing hadn't started yet when quit was requested.
            if let Some(daemon) = &state.daemon {
                daemon.kill_sync();
            }
            // process::exit bypasses iced/winit exit machinery that hangs when
            // NSApp.stop() is called from inside NSMenu's modal tracking loop.
            std::process::exit(0);
        }

        Message::OpenAddFolder => {
            state.folder_edit = Some(FolderEditState::new());
            open_or_show_edit_window(state)
        }

        Message::OpenEditFolder(folder_id) => {
            if let Some(f) = state.folders.iter().find(|f| f.config.id == folder_id) {
                state.folder_edit = Some(FolderEditState::from_config(&f.config));
            }
            open_or_show_edit_window(state)
        }

        Message::FolderEditWindowOpened(_id) => Task::none(),

        Message::FolderEditLabelChanged(s) => {
            if let Some(e) = state.folder_edit.as_mut() { e.label = s; }
            Task::none()
        }
        Message::FolderEditIdChanged(s) => {
            if let Some(e) = state.folder_edit.as_mut() { e.id = s; }
            Task::none()
        }
        Message::FolderEditPathChanged(s) => {
            if let Some(e) = state.folder_edit.as_mut() { e.path = s; }
            Task::none()
        }
        Message::FolderEditTypeChanged(s) => {
            if let Some(e) = state.folder_edit.as_mut() { e.folder_type = s; }
            Task::none()
        }
        Message::FolderEditPausedToggled => {
            if let Some(e) = state.folder_edit.as_mut() { e.paused = !e.paused; }
            Task::none()
        }
        Message::FolderEditWatcherToggled => {
            if let Some(e) = state.folder_edit.as_mut() { e.fs_watcher_enabled = !e.fs_watcher_enabled; }
            Task::none()
        }
        Message::FolderEditRescanChanged(s) => {
            if let Some(e) = state.folder_edit.as_mut() { e.rescan_interval_s = s; }
            Task::none()
        }
        Message::FolderEditDeviceToggled(device_id) => {
            if let Some(e) = state.folder_edit.as_mut() {
                if !e.selected_device_ids.remove(&device_id) {
                    e.selected_device_ids.insert(device_id);
                }
            }
            Task::none()
        }

        Message::FolderEditSave => {
            let Some(edit) = &state.folder_edit else { return Task::none() };
            let Some(client) = state.api_client.clone() else { return Task::none() };
            let folder = edit.to_folder_config();
            Task::perform(
                async move { client.put_folder(&folder).await },
                |r| match r {
                    Ok(()) => Message::FolderSaved,
                    Err(e) => Message::FolderSaveError(e.to_string()),
                },
            )
        }

        Message::FolderSaved => {
            state.folder_edit = None;
            let close = hide_edit_window(state);
            if let Some(client) = state.api_client.clone() {
                Task::batch([close, load_config(client)])
            } else {
                close
            }
        }

        Message::FolderSaveError(e) => {
            if let Some(edit) = state.folder_edit.as_mut() { edit.error = Some(e); }
            Task::none()
        }

        Message::FolderEditDelete => {
            if let Some(e) = state.folder_edit.as_mut() { e.confirm_delete = true; }
            Task::none()
        }

        Message::FolderEditCancelDelete => {
            if let Some(e) = state.folder_edit.as_mut() { e.confirm_delete = false; }
            Task::none()
        }

        Message::FolderEditConfirmDelete => {
            let Some(edit) = &state.folder_edit else { return Task::none() };
            let Some(client) = state.api_client.clone() else { return Task::none() };
            let folder_id = edit.id.clone();
            Task::perform(
                async move { client.delete_folder(&folder_id).await },
                |r| match r {
                    Ok(()) => Message::FolderDeleted,
                    Err(e) => Message::FolderDeleteError(e.to_string()),
                },
            )
        }

        Message::FolderDeleted => {
            state.folder_edit = None;
            let close = hide_edit_window(state);
            if let Some(client) = state.api_client.clone() {
                Task::batch([close, load_config(client)])
            } else {
                close
            }
        }

        Message::FolderDeleteError(e) => {
            if let Some(edit) = state.folder_edit.as_mut() {
                edit.confirm_delete = false;
                edit.error = Some(e);
            }
            Task::none()
        }

        Message::FolderEditCancel => hide_edit_window(state),

        Message::ApiError(e) => {
            error!("API error: {e}");
            Task::none()
        }

        Message::Noop => Task::none(),
    }
}

// ── View ─────────────────────────────────────────────────────────────────────

pub fn view(state: &State, window: window::Id) -> Element<'_, Message> {
    if Some(window) == state.folder_edit_window {
        return match &state.folder_edit {
            Some(edit) => ui::folder_edit::view(edit, &state.devices),
            None => iced::widget::text("").into(),
        };
    }
    if Some(window) == state.device_info_window {
        let local_files: u64 = state.folders.iter()
            .filter_map(|f| f.status.as_ref())
            .map(|s| s.local_files)
            .sum();
        let local_bytes: u64 = state.folders.iter()
            .filter_map(|f| f.status.as_ref())
            .map(|s| s.local_bytes)
            .sum();
        ui::device_info::view(
            state.uptime_secs,
            state.download_total,
            state.upload_total,
            local_files,
            local_bytes,
            state.listeners_active,
            state.listeners_total,
            state.discovery_enabled,
            state.discovery_active,
            state.discovery_total,
        )
    } else {
        dashboard::view(
            state.version.as_deref(),
            state.my_device_id.as_deref(),
            &state.folders,
            &state.devices,
            state.connected,
            state.gui_url.as_deref(),
        )
    }
}

// ── Subscription ─────────────────────────────────────────────────────────────

pub fn subscription(state: &State) -> Subscription<Message> {
    let window_events = event::listen_with(|event, _status, id| match event {
        iced::Event::Window(window::Event::Opened { .. }) => Some(Message::WindowOpened(id)),
        iced::Event::Window(window::Event::CloseRequested) => {
            Some(Message::WindowCloseRequested(id))
        }
        _ => None,
    });

    let tray_sub = tray::subscription();

    let syncthing_sub = if let Some(client) = &state.api_client {
        api_events::subscription(client.clone())
    } else {
        Subscription::none()
    };

    Subscription::batch([window_events, tray_sub, syncthing_sub])
}

// ── Helpers ──────────────────────────────────────────────────────────────────

fn load_config(client: Arc<ApiClient>) -> Task<Message> {
    Task::perform(
        async move { client.get_config().await },
        |r| match r {
            Ok(c) => Message::ConfigLoaded(Box::new(c)),
            Err(e) => Message::ApiError(e.to_string()),
        },
    )
}

fn load_status(client: Arc<ApiClient>) -> Task<Message> {
    Task::perform(
        async move { client.get_status().await },
        |r| match r {
            Ok(s) => Message::StatusLoaded(Box::new(s)),
            Err(e) => Message::ApiError(e.to_string()),
        },
    )
}

fn load_version(client: Arc<ApiClient>) -> Task<Message> {
    Task::perform(
        async move { client.get_version().await },
        |r| match r {
            Ok(v) => Message::VersionLoaded(Box::new(v)),
            Err(e) => Message::ApiError(e.to_string()),
        },
    )
}

fn load_connections(client: Arc<ApiClient>) -> Task<Message> {
    Task::perform(
        async move { client.get_connections().await },
        |r| match r {
            Ok(c) => Message::ConnectionsLoaded(Box::new(c)),
            Err(e) => Message::ApiError(e.to_string()),
        },
    )
}

fn api_fire<F, Fut>(client: Option<Arc<ApiClient>>, f: F) -> Task<Message>
where
    F: FnOnce(Arc<ApiClient>) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = anyhow::Result<()>> + Send,
{
    match client {
        Some(c) => Task::perform(async move { f(c).await }, |r| match r {
            Ok(()) => Message::Noop,
            Err(e) => Message::ApiError(e.to_string()),
        }),
        None => Task::none(),
    }
}

fn compute_status_color(folders: &[FolderState], connected: bool) -> StatusColor {
    if !connected {
        return StatusColor::Disconnected;
    }
    let mut has_error = false;
    let mut has_syncing = false;
    let mut has_paused = false;
    for f in folders {
        if f.config.paused {
            has_paused = true;
            continue;
        }
        match f.status.as_ref().map(|s| s.state.as_str()).unwrap_or("") {
            "error" => has_error = true,
            "syncing" | "scanning" => has_syncing = true,
            _ => {}
        }
    }
    if has_error {
        StatusColor::Error
    } else if has_syncing {
        StatusColor::Syncing
    } else if has_paused && folders.iter().all(|f| f.config.paused) {
        StatusColor::Paused
    } else {
        StatusColor::Idle
    }
}

fn update_tray_icon(state: &mut State) {
    let new_color = compute_status_color(&state.folders, state.connected);
    if new_color == state.tray_status {
        return;
    }
    state.tray_status = new_color;
    tray::update_icon(new_color);
}

fn show_window(id: Option<window::Id>) -> Task<Message> {
    let Some(id) = id else { return Task::none() };
    window::gain_focus(id)
}

fn open_or_show_edit_window(state: &mut State) -> Task<Message> {
    if let Some(id) = state.folder_edit_window {
        Task::batch([
            window::set_mode(id, window::Mode::Windowed),
            window::gain_focus(id),
        ])
    } else {
        let (id, task) = window::open(window::Settings {
            size: iced::Size::new(420.0, 500.0),
            resizable: false,
            exit_on_close_request: false,
            ..Default::default()
        });
        state.folder_edit_window = Some(id);
        task.map(Message::FolderEditWindowOpened)
    }
}

fn hide_edit_window(state: &State) -> Task<Message> {
    match state.folder_edit_window {
        Some(id) => window::set_mode(id, window::Mode::Hidden),
        None => Task::none(),
    }
}

#[cfg(target_os = "macos")]
fn activate_app() {
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;
    // Safety: update() is driven by the iced/winit event loop, which on macOS
    // must run on the main thread.
    let mtm = MainThreadMarker::new().expect("activate_app must be called on the main thread");
    #[allow(deprecated)]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
}
