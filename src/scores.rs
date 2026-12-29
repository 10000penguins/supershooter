//! The high scores, kept in a small text file next to the program. Every
//! balance version has its own list, so that rebalancing the game never makes
//! old scores unbeatable, and never erases them either.

use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Major and minor version from Cargo.toml. Raise the minor version whenever
/// scores stop being comparable; the patch number does not matter here.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"));
/// Entries on a list. Every player's own best ones are kept, for each version.
pub const TOP: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub version: String,
    pub name: String,
    pub score: u32,
    /// The wave reached, or "WON".
    pub reached: String,
}

pub struct Scores {
    entries: Vec<Entry>,
    /// `None` if the file cannot be used: scores then last until you quit.
    path: Option<PathBuf>,
}

impl Scores {
    /// Loads the scores from next to the program.
    pub fn load() -> Self {
        let path = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("scores.txt")));
        match path {
            Some(path) => Self::load_from(&path),
            None => Scores { entries: vec![], path: None },
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let (text, path) = match fs::read_to_string(path) {
            Ok(text) => (text, Some(path.to_path_buf())),
            Err(e) if e.kind() == ErrorKind::NotFound => (String::new(), Some(path.to_path_buf())),
            Err(e) => {
                // Do not overwrite scores that we could not read.
                println!("scores will not be saved: {}: {e}", path.display());
                (String::new(), None)
            }
        };
        let entries = text.lines().filter_map(parse).collect();
        Scores { entries, path }
    }

    /// The best scores of everyone, or of one player, best first.
    pub fn list(&self, version: &str, player: Option<&str>) -> Vec<&Entry> {
        let wanted = |e: &&Entry| e.version == version && player.is_none_or(|name| e.name == name);
        self.entries.iter().filter(wanted).take(TOP).collect()
    }

    /// Everyone with a score, best player first.
    pub fn players(&self, version: &str) -> Vec<&str> {
        let mut names: Vec<&str> = vec![];
        for e in self.entries.iter().filter(|e| e.version == version) {
            if !names.contains(&e.name.as_str()) {
                names.push(&e.name);
            }
        }
        names
    }

    pub fn best(&self) -> u32 {
        self.list(VERSION, None).first().map_or(0, |e| e.score)
    }

    /// The current version, then the others that have scores, newest first.
    pub fn versions(&self) -> Vec<String> {
        let mut others: Vec<String> = self.entries.iter().map(|e| e.version.clone()).collect();
        others.retain(|v| v != VERSION);
        others.sort_by_key(|v| std::cmp::Reverse(v.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>()));
        others.dedup();
        others.insert(0, VERSION.to_string());
        others
    }

    /// Whether a score makes it onto everyone's list of the current version.
    pub fn is_high(&self, score: u32) -> bool {
        let list = self.list(VERSION, None);
        score > 0 && (list.len() < TOP || list.last().is_some_and(|last| score > last.score))
    }

    /// Adds a score and saves. Returns its position, from 0, among everyone's
    /// scores and among the player's own.
    pub fn add(&mut self, name: &str, score: u32, reached: String) -> (usize, usize) {
        // Below equal scores: whoever was first stays ahead.
        let ahead = |e: &&Entry| e.version == VERSION && e.score >= score;
        let rank = self.entries.iter().filter(ahead).count();
        let own_rank = self.entries.iter().filter(ahead).filter(|e| e.name == name).count();
        self.entries.push(Entry { version: VERSION.into(), name: name.into(), score, reached });
        // Stable, so equal scores keep their order.
        self.entries.sort_by_key(|e| std::cmp::Reverse(e.score));
        let mut kept = 0;
        self.entries.retain(|e| {
            let same = e.version == VERSION && e.name == name;
            kept += same as usize;
            !same || kept <= TOP
        });
        if let Err(e) = self.save() {
            println!("cannot save scores: {e}");
        }
        (rank, own_rank)
    }

    /// Writes a new file, then swaps it in, so that losing power halfway cannot
    /// destroy the old scores.
    fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else { return Ok(()) };
        let mut text = String::new();
        for e in &self.entries {
            text += &format!("{}\t{}\t{}\t{}\n", e.version, e.name, e.score, e.reached);
        }
        let new = path.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, path)
    }
}

/// One line: version, name, score and wave, separated by tabs.
fn parse(line: &str) -> Option<Entry> {
    let mut parts = line.split('\t').map(str::to_string);
    let (version, name) = (parts.next()?, parts.next()?);
    let score = parts.next()?.parse().ok()?;
    Some(Entry { version, name, score, reached: parts.next()? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("supershooter-{}-{name}.txt", std::process::id()));
        let _ = fs::remove_file(&path);
        path
    }

    #[test]
    fn keeps_the_best_and_survives_a_restart() {
        let path = temporary("best");
        let mut s = Scores::load_from(&path);
        assert!(s.is_high(1) && !s.is_high(0));
        for i in 1..=12 {
            s.add("ABC", i * 100, i.to_string());
        }
        assert_eq!(s.add("NEW", 1000, "7".into()), (3, 0), "below the equal score");
        let s = Scores::load_from(&path);
        let scores: Vec<u32> = s.list(VERSION, None).iter().map(|e| e.score).collect();
        assert_eq!(scores, [1200, 1100, 1000, 1000, 900, 800, 700, 600, 500, 400]);
        assert_eq!((s.list(VERSION, None)[3].name.as_str(), s.best()), ("NEW", 1200));
        assert!(!s.is_high(400) && s.is_high(401));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn every_player_keeps_a_list() {
        let path = temporary("players");
        let mut s = Scores::load_from(&path);
        for i in 1..=15 {
            s.add("PRO", 1000 + i, "20".into());
        }
        assert_eq!(s.add("NEW", 50, "2".into()), (10, 0), "not a high score, but kept");
        assert_eq!(s.add("NEW", 40, "2".into()), (11, 1));
        let s = Scores::load_from(&path);
        assert_eq!(s.players(VERSION), ["PRO", "NEW"]);
        assert!(s.list(VERSION, None).iter().all(|e| e.name == "PRO"));
        assert_eq!(s.list(VERSION, Some("PRO")).len(), TOP);
        assert_eq!(s.list(VERSION, Some("NEW")).iter().map(|e| e.score).collect::<Vec<_>>(), [50, 40]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn versions_have_separate_lists() {
        let path = temporary("versions");
        fs::write(&path, "0.0\tOLD\t999999\tWON\nrubbish\n0.10\tTEN\t5\t1\n0.0\tTWO\tx\t1\n").unwrap();
        let mut s = Scores::load_from(&path);
        assert!(s.is_high(10), "old scores do not count");
        assert_eq!(s.add("ME", 10, "1".into()), (0, 0));
        assert_eq!(s.versions(), [VERSION, "0.10", "0.0"]);
        let s = Scores::load_from(&path);
        assert_eq!((s.list("0.0", None)[0].score, s.list(VERSION, None)[0].score), (999_999, 10));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn unreadable_scores_are_never_overwritten() {
        let path = temporary("broken");
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        let mut s = Scores::load_from(&path);
        s.add("ME", 10, "1".into());
        assert_eq!(s.best(), 10);
        assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);
        fs::remove_file(path).unwrap();
    }
}
