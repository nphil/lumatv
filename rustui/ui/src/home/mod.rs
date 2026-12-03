//! Home, the `home` kind (`docs/research/rust-shell-plan.md` phase 3): the wallpaper, the status bar with the profile chip, the cards
//! (clock, weather, at home, news, cameras, smart home), the dock, the library, search with the keyboard hook, the layout editor with its live
//! preview, and "Who's watching?" with the switch veil, drawn on stack 0 under the compositor's windows with the flowing focus on every
//! focusable. The models are pure ([`model::Home`] and its parts); [`surface::HomeSurface`] draws them with the kit.

pub mod apps;
pub mod bar_date;
pub mod calendar_card;
pub mod calendar_page;
pub mod calendar_surface;
pub mod clock;
pub mod clock_card;
pub(crate) mod dashboard;
mod dashboard_sheet;
mod dashboard_sizes;
pub mod dock;
pub mod edit_menus;
pub mod edit_menus_surface;
pub mod thumbs_surface;
pub mod editor;
pub mod grid;
pub mod layers;
pub mod model;
pub mod onhome;
pub mod picker;
pub mod radar_pics;
pub mod radar_surface;
pub mod radar_view;
pub mod radar_zoom;
pub mod popover;
pub mod clock_page;
pub mod clock_surface;
pub mod popup;
pub mod popup_surface;
pub mod search;
pub mod strip;
pub mod stills;
pub mod surface;
pub mod wallpaper;
pub mod wallvideo;
pub mod weather_art;
pub mod weather_card;
pub mod weather_gfx;
pub mod weather_sprites;
pub mod weather_view;
pub mod weather_week;
pub mod widgets;
pub mod zones;

pub use model::Home;
pub use surface::HomeSurface;
