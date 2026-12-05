//! Ready to watch (`helper/app/src/ready.rs`): a title requested in Marquee has finished downloading. The helper's topic `ready` is
//! `{chip, items}`, oldest first, each item a title with its art as files; this reads it, tells what is news, and says what a card
//! shows of it. The queue, the keys and the drawing are the cards' ([`super::cards`], [`super::overlay`], [`super::cards_surface`]).

use serde_json::{Value, json};
use std::path::PathBuf;

pub const TOPIC: &str = "ready";
/// The app OK opens a title in.
pub const MARQUEE: &str = "com.beb.plxnative";
/// The kind the snooze and the missed list know the notice by (`dnd.rs`).
pub const KIND: &str = "plugin:ready";
/// How long a card stands, and the chip over video.
pub const CARD_MS: u64 = 10_000;
pub const CHIP_MS: u64 = 6_000;
/// How long a card waits behind others or behind a video that is not to be disturbed.
pub const WAIT_MS: u64 = 300_000;
/// A title published longer ago than this was there before this screen was: it is not news.
const FRESH_MS: u64 = 90_000;
/// Titles that come within this long of each other share a card.
pub const BATCH_MS: u64 = 4_000;
/// The rows a stack draws, the featured title included; the rest are counted.
pub const STACK_ROWS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Movie,
    Show,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub id: String,
    pub rev: u64,
    pub kind: Kind,
    pub title: String,
    pub year: u32,
    pub tmdb: u64,
    pub rating_key: String,
    /// Minutes; one episode's for a show.
    pub runtime: u32,
    /// Percent.
    pub score: u32,
    pub cert: String,
    pub genres: Vec<String>,
    /// Who asked for it.
    pub by: Vec<String>,
    pub season: u32,
    pub season_to: u32,
    pub ep_from: u32,
    pub ep_to: u32,
    pub episodes: u32,
    pub poster: Option<PathBuf>,
    pub backdrop: Option<PathBuf>,
    /// The Settings page's test: it opens nothing and has nobody to snooze.
    pub test: bool,
    pub pub_at: u64,
}

/// What a card of this kind holds: the featured title first, then the others it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub titles: Vec<Title>,
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn num(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn strings(v: &Value, k: &str) -> Vec<String> {
    v.get(k).and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

fn path(v: &Value, k: &str) -> Option<PathBuf> {
    v.get(k).and_then(Value::as_str).filter(|p| !p.is_empty()).map(PathBuf::from)
}

impl Title {
    fn from_json(v: &Value) -> Option<Self> {
        let id = text(v, "id");
        let title = text(v, "title");
        if id.is_empty() || title.is_empty() {
            return None;
        }
        Some(Self {
            id,
            rev: num(v, "rev"),
            kind: if text(v, "kind") == "show" { Kind::Show } else { Kind::Movie },
            title,
            year: num(v, "year") as u32,
            tmdb: num(v, "tmdb"),
            // the server's key is a string; a number is taken as its digits
            rating_key: v.get("ratingKey").map_or_else(String::new, |k| k.as_str().map_or_else(|| k.as_u64().map(|n| n.to_string()).unwrap_or_default(), str::to_string)),
            runtime: num(v, "runtime") as u32,
            score: num(v, "score") as u32,
            cert: text(v, "cert"),
            genres: strings(v, "genres"),
            by: strings(v, "by"),
            season: num(v, "season") as u32,
            season_to: num(v, "seasonTo") as u32,
            ep_from: num(v, "epFrom") as u32,
            ep_to: num(v, "epTo") as u32,
            episodes: num(v, "episodes") as u32,
            poster: path(v, "poster"),
            backdrop: path(v, "backdrop"),
            test: v.get("test").and_then(Value::as_bool) == Some(true),
            pub_at: num(v, "pubAt"),
        })
    }

    /// Whether it is news at `now`: published a moment ago, not before this screen came.
    pub fn fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.pub_at) < FRESH_MS
    }

    /// What it shows under the title: a film's year, kind and length; a show's season and episodes.
    pub fn meta(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        match self.kind {
            Kind::Movie => {
                if self.year > 0 {
                    parts.push(self.year.to_string());
                }
                parts.push("Movie".into());
                if self.runtime > 0 {
                    parts.push(runtime(self.runtime));
                }
            }
            Kind::Show => {
                if self.season > 0 {
                    parts.push(if self.season_to > self.season { format!("Seasons {}\u{2013}{}", self.season, self.season_to) } else { format!("Season {}", self.season) });
                }
                match (self.ep_from, self.ep_to) {
                    (a, b) if a > 0 && b > a && self.season_to <= self.season => parts.push(format!("Episodes {a}\u{2013}{b}")),
                    (a, _) if a > 0 && self.episodes == 1 => parts.push(format!("Episode {a}")),
                    _ => {}
                }
                if parts.is_empty() {
                    parts.push(if self.year > 0 { format!("{} \u{b7} Series", self.year) } else { "Series".into() });
                }
            }
        }
        parts.join(" \u{b7} ")
    }

    /// "6 new episodes" for a show that brought more than one.
    pub fn group(&self) -> Option<String> {
        (self.kind == Kind::Show && self.episodes > 1).then(|| format!("{} new episodes", self.episodes))
    }

    /// The first requester's name, the one a snooze of "this person" is for.
    pub fn who(&self) -> Option<&str> {
        self.by.first().map(String::as_str)
    }

    /// "Requested by Sam", "Requested by Sam and Isabel", "Requested by Sam, Isabel and Mia".
    pub fn requested(&self) -> String {
        match self.by.as_slice() {
            [] => String::new(),
            [one] => format!("Requested by {one}"),
            [init @ .., last] => format!("Requested by {} and {last}", init.join(", ")),
        }
    }

    /// What Marquee is launched with: the title by its Plex key, with the TMDB id for when the library has not caught up.
    pub fn open(&self) -> Value {
        json!({"open": {"plex": {"ratingKey": self.rating_key}, "tmdb": self.tmdb, "kind": if self.kind == Kind::Show { "show" } else { "movie" }, "from": "lumatv-ready"}})
    }
}

fn runtime(min: u32) -> String {
    if min >= 60 { if min % 60 == 0 { format!("{}h", min / 60) } else { format!("{}h {}m", min / 60, min % 60) } } else { format!("{min}m") }
}

impl Card {
    pub fn featured(&self) -> &Title {
        &self.titles[0]
    }

    /// Whether one of its titles is the Settings page's test.
    pub fn test(&self) -> bool {
        self.titles.iter().all(|t| t.test)
    }

    /// The words of the card's heading line in the chip: the title, or how many titles when there are several.
    pub fn headline(&self) -> String {
        match self.titles.len() {
            1 => self.titles[0].title.clone(),
            n => format!("{} and {} more", self.titles[0].title, n - 1),
        }
    }
}

/// The topic as it stands: whether the chip is on over full-screen video, and the titles, oldest first.
pub fn parse(data: &Value) -> (bool, Vec<Title>) {
    let chip = data.get("chip").and_then(Value::as_bool) == Some(true);
    let items = data.get("items").and_then(Value::as_array).map(|l| l.iter().filter_map(Title::from_json).collect()).unwrap_or_default();
    (chip, items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show() -> Value {
        json!({"id": "tv-95396", "rev": 3, "kind": "show", "title": "Severance", "year": 2022, "tmdb": 95396, "ratingKey": "23400", "runtime": 55, "score": 94,
               "cert": "TV-MA", "genres": ["Drama", "Sci-Fi"], "by": ["Sam", "Isabel"], "season": 2, "epFrom": 5, "epTo": 10, "episodes": 6, "pubAt": 1000})
    }

    #[test]
    fn a_title_is_read_with_what_the_card_says_of_it() {
        let (chip, titles) = parse(&json!({"chip": true, "items": [show(), {"id": "movie-1", "title": "Dune", "year": 2021, "kind": "movie", "runtime": 155, "ratingKey": 7}, {"id": "", "title": "x"}]}));
        assert!(chip);
        assert_eq!(titles.len(), 2, "one without an id is nothing");
        let s = &titles[0];
        assert_eq!((s.meta().as_str(), s.group().as_deref(), s.requested().as_str()), ("Season 2 \u{b7} Episodes 5\u{2013}10", Some("6 new episodes"), "Requested by Sam and Isabel"));
        let m = &titles[1];
        assert_eq!((m.meta().as_str(), m.group(), m.rating_key.as_str()), ("2021 \u{b7} Movie \u{b7} 2h 35m", None, "7"));
        assert_eq!(s.open(), json!({"open": {"plex": {"ratingKey": "23400"}, "tmdb": 95396, "kind": "show", "from": "lumatv-ready"}}));
    }

    #[test]
    fn what_was_published_before_this_screen_came_is_not_news() {
        let (_, t) = parse(&json!({"items": [show()]}));
        assert!(t[0].fresh(1000 + 89_000));
        assert!(!t[0].fresh(1000 + 90_000));
    }

    #[test]
    fn one_episode_and_a_season_pack_and_a_whole_run_are_told_apart() {
        let mut t = Title::from_json(&show()).unwrap();
        t.episodes = 1;
        t.ep_from = 7;
        t.ep_to = 7;
        assert_eq!(t.meta(), "Season 2 \u{b7} Episode 7");
        t.season_to = 4;
        t.episodes = 30;
        assert_eq!(t.meta(), "Seasons 2\u{2013}4");
        t.season = 0;
        t.season_to = 0;
        t.ep_from = 0;
        assert_eq!(t.meta(), "2022 \u{b7} Series");
    }
}
