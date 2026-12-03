// The TV UI owns this model and runs its tests; the helper uses the same geometry without linking the UI.
#[path = "../../../rustui/ui/src/home/grid.rs"]
pub mod grid;

/// The shipped layout with only the shell and the Apps dock: where a new profile starts.
pub fn shipped_dock_home() -> serde_json::Value {
    let mut layout = grid::shipped();
    let dock: Vec<_> = grid::widgets(&layout).iter().filter(|w| w.get("type").and_then(serde_json::Value::as_str) == Some("dock")).cloned().collect();
    layout["widgets"] = serde_json::Value::Array(dock);
    layout
}
