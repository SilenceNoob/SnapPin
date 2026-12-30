//! Optional niri integration. Only geometry is deserialized. If the IPC
//! version is incompatible or unavailable, manual selection still works.
use super::Output;
use egui::{Rect, vec2};
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    time::Duration,
};

#[derive(Deserialize)]
enum Reply<T> {
    Ok(T),
}
#[derive(Deserialize)]
enum Response {
    Version(String),
    FocusedOutput(Option<NamedOutput>),
    Workspaces(Vec<Workspace>),
    Windows(Vec<Window>),
}

pub(super) fn present() -> bool {
    matches!(query("Version"),Some(Response::Version(version)) if !version.is_empty())
}

#[derive(Deserialize)]
struct NamedOutput {
    name: String,
}
#[derive(Deserialize)]
struct Workspace {
    id: u64,
    output: Option<String>,
    is_active: bool,
}
#[derive(Deserialize)]
struct Window {
    workspace_id: Option<u64>,
    is_floating: bool,
    is_focused: bool,
    layout: Layout,
}
#[derive(Deserialize)]
struct Layout {
    tile_pos_in_workspace_view: Option<(f32, f32)>,
    window_offset_in_tile: (f32, f32),
    window_size: (i32, i32),
}

fn query(kind: &str) -> Option<Response> {
    let mut socket = UnixStream::connect(std::env::var_os("NIRI_SOCKET")?).ok()?;
    let timeout = Some(Duration::from_millis(65));
    socket.set_read_timeout(timeout).ok()?;
    socket.set_write_timeout(timeout).ok()?;
    writeln!(socket, "\"{kind}\"").ok()?;
    let mut bytes = Vec::new();
    BufReader::new(socket.take(4 * 1024 * 1024))
        .read_until(b'\n', &mut bytes)
        .ok()?;
    let Reply::Ok(response) = serde_json::from_slice(&bytes).ok()?;
    Some(response)
}

pub(super) fn focused(outputs: &[Output]) -> Option<u32> {
    let Response::FocusedOutput(Some(focus)) = query("FocusedOutput")? else {
        return None;
    };
    outputs
        .iter()
        .find(|o| o.name == focus.name)
        .map(|o| o.screen.id)
}

pub(super) fn windows(outputs: &[Output]) -> Option<Vec<Rect>> {
    let Response::Workspaces(workspaces) = query("Workspaces")? else {
        return None;
    };
    let Response::Windows(mut windows) = query("Windows")? else {
        return None;
    };
    windows.sort_by_key(|w| (!w.is_floating, !w.is_focused));
    Some(
        windows
            .into_iter()
            .filter_map(|window| {
                let id = window.workspace_id?;
                let workspace = workspaces.iter().find(|w| w.is_active && w.id == id)?;
                let name = workspace.output.as_ref()?;
                let screen = outputs.iter().find(|o| &o.name == name)?.screen.rect;
                let layout = window.layout;
                let (x, y) = layout.tile_pos_in_workspace_view?;
                let (dx, dy) = layout.window_offset_in_tile;
                let (w, h) = layout.window_size;
                let rect = Rect::from_min_size(
                    screen.min + vec2(x + dx, y + dy),
                    vec2(w as f32, h as f32),
                )
                .intersect(screen);
                rect.is_positive().then_some(rect)
            })
            .collect(),
    )
}
