//! Files of the player: settings and the saved game.
//!
//! Files are replaced atomically, and one that cannot be read is moved aside, never
//! overwritten.

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

use sim::{GameState, save};
use worldgen::GENERATOR_VERSION;

use crate::settings::Settings;

const SETTINGS: &str = "settings.json";
const SAVE: &str = "save.json";

/// What was found under a name.
#[derive(Debug, PartialEq)]
pub enum Loaded<T> {
    Missing,
    Ready(T),
    /// The file could not be used.
    Broken(Broken),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Broken {
    pub reason: String,
    /// The name it was given, or `None` if it is still in place.
    pub moved_to: Option<String>,
}

/// The folder of the game below the one for all programs. The game had another name once, and its
/// files move along.
fn user_folder(programs: &Path) -> PathBuf {
    let folder = programs.join(crate::TITLE);
    let old = programs.join("Survivor");
    if folder.exists() || !old.is_dir() {
        return folder;
    }
    match fs::rename(&old, &folder) {
        Ok(()) => folder,
        Err(error) => {
            log::warn!("the files stay in {}: {error}", old.display());
            old
        }
    }
}

pub struct Storage {
    folder: PathBuf,
    /// Files that are still in place although they are broken. They are never written to.
    locked: Vec<&'static str>,
    /// The save being written.
    writing: Option<JoinHandle<io::Result<()>>>,
}

impl Storage {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            locked: Vec::new(),
            writing: None,
        }
    }

    /// The folder of the current user, or `None` if the system does not say where that is.
    pub fn for_user() -> Option<Self> {
        let folder = env::var_os("APPDATA").filter(|path| !path.is_empty())?;
        Some(Self::new(user_folder(Path::new(&folder))))
    }

    pub fn load_settings(&mut self) -> Loaded<Settings> {
        self.load(SETTINGS, Settings::from_json)
    }

    pub fn save_settings(&mut self, settings: &Settings) -> io::Result<()> {
        self.check(SETTINGS)?;
        write_atomically(&self.folder.join(SETTINGS), &settings.to_json())
    }

    pub fn load_game(&mut self) -> Loaded<GameState> {
        // Whatever is still being written is newer than the file.
        self.finish_logged();
        self.load(SAVE, |json| {
            save::from_json(json, GENERATOR_VERSION).map_err(|e| e.to_string())
        })
    }

    /// Starts writing a save on another thread, because a whole forest and the
    /// disk can take many frames.
    pub fn save_game(&mut self, state: &GameState) -> io::Result<()> {
        self.check(SAVE)?;
        self.finish_logged();
        let state = state.clone();
        let path = self.folder.join(SAVE);
        self.writing = Some(thread::spawn(move || {
            let json = save::to_json(&state, GENERATOR_VERSION).map_err(io::Error::other)?;
            write_atomically(&path, &json)
        }));
        Ok(())
    }

    /// The result of the last save once it is written, reported once. Does not wait.
    pub fn poll(&mut self) -> Option<io::Result<()>> {
        self.writing
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
            .then(|| self.finish())
    }

    /// Waits until the last save is on disk.
    pub fn finish(&mut self) -> io::Result<()> {
        match self.writing.take() {
            Some(thread) => thread
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("the writing thread panicked"))),
            None => Ok(()),
        }
    }

    /// For when a failure of the last save must not stop what comes next.
    fn finish_logged(&mut self) {
        if let Err(error) = self.finish() {
            log::error!("the last save failed: {error}");
        }
    }

    /// Puts the current save away under a free name, such as `save.finished-1.json`.
    pub fn retire_game(&mut self, label: &str) -> io::Result<()> {
        self.check(SAVE)?;
        self.finish_logged();
        match move_aside(&self.folder.join(SAVE), label) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result.map(drop),
        }
    }

    fn check(&self, name: &str) -> io::Result<()> {
        if self.locked.contains(&name) {
            return Err(io::Error::other(format!(
                "{name} is unreadable and could not be moved aside"
            )));
        }
        Ok(())
    }

    fn load<T>(
        &mut self,
        name: &'static str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> Loaded<T> {
        let path = self.folder.join(name);
        let content = match fs::read(&path) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|e| e.to_string()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
            Err(error) => {
                // It may be fine and only out of reach right now, so leave it alone.
                self.locked.push(name);
                return Loaded::Broken(Broken {
                    reason: error.to_string(),
                    moved_to: None,
                });
            }
        };
        let reason = match content.and_then(|text| parse(&text)) {
            Ok(value) => {
                self.locked.retain(|locked| *locked != name);
                return Loaded::Ready(value);
            }
            Err(reason) => reason,
        };
        log::warn!("{} is unusable: {reason}", path.display());
        let moved_to = move_aside(&path, "broken")
            .inspect_err(|error| log::error!("cannot move {} aside: {error}", path.display()))
            .ok();
        if moved_to.is_none() {
            self.locked.push(name);
        }
        Loaded::Broken(Broken { reason, moved_to })
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.finish_logged();
    }
}

/// Renames `save.json` to the first free name of `save.broken-1.json`, `save.broken-2.json`...
/// where `label` is "broken". Returns the new name.
fn move_aside(path: &Path, label: &str) -> io::Result<String> {
    let stem = (path.file_stem().and_then(|stem| stem.to_str()))
        .ok_or_else(|| io::Error::other("the file has no name"))?;
    let name = (1..1000)
        .map(|i| format!("{stem}.{label}-{i}.json"))
        .find(|name| !path.with_file_name(name).exists())
        .ok_or_else(|| io::Error::other("there are too many old files"))?;
    fs::rename(path, path.with_file_name(&name))?;
    Ok(name)
}

/// Replaces a file in one step: after a crash there is either the old or the new content.
fn write_atomically(path: &Path, content: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(content.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder of its own for each test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            Self(env::temp_dir().join(format!("keelhaven-test-{}-{id}", std::process::id())))
        }

        fn storage(&self) -> Storage {
            Storage::new(self.0.clone())
        }

        fn write(&self, name: &str, content: &[u8]) {
            fs::create_dir_all(&self.0).unwrap();
            fs::write(self.0.join(name), content).unwrap();
        }

        fn files(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            let mut names: Vec<_> = entries
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn game(day: u32) -> GameState {
        let mut state = GameState::new(7, Vec3::ZERO, Vec3::X, |_| Vec3::Z);
        state.day_night.day = day;
        state
    }

    #[test]
    fn the_files_of_the_old_name_move_along() {
        let programs = Folder::new();
        let old = programs.0.join("Survivor");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(SETTINGS), "{}").unwrap();
        let folder = user_folder(&programs.0);
        assert_eq!(folder, programs.0.join(crate::TITLE));
        assert!(folder.join(SETTINGS).exists() && !old.exists());
        // Never over files that are already there.
        fs::create_dir_all(&old).unwrap();
        assert_eq!(user_folder(&programs.0), folder);
        assert!(old.exists() && folder.join(SETTINGS).exists());
    }

    #[test]
    fn nothing_is_there_at_first() {
        let folder = Folder::new();
        assert_eq!(folder.storage().load_settings(), Loaded::Missing);
        assert_eq!(folder.storage().load_game(), Loaded::Missing);
        assert!(folder.storage().retire_game("previous").is_ok());
        assert!(!folder.0.exists(), "reading must not create anything");
    }

    #[test]
    fn files_are_replaced_and_read_back() {
        let folder = Folder::new();
        let mut storage = folder.storage();
        for day in [1, 2, 3] {
            storage.save_game(&game(day)).unwrap();
        }
        assert_eq!(storage.load_game(), Loaded::Ready(game(3)));

        let settings = Settings {
            show_fps: true,
            ..Default::default()
        };
        storage.save_settings(&Settings::default()).unwrap();
        storage.save_settings(&settings).unwrap();
        assert_eq!(storage.load_settings(), Loaded::Ready(settings));
        assert_eq!(folder.files(), ["save.json", "settings.json"]);
    }

    #[test]
    fn broken_files_are_moved_aside_and_kept() {
        let folder = Folder::new();
        let old = save::to_json(&game(1), GENERATOR_VERSION)
            .unwrap()
            .replacen(
                &format!("\"version\":{}", save::SAVE_VERSION),
                "\"version\":1",
                1,
            );
        let broken: [&[u8]; 4] = [b"", b"{\"version\":", &[0xff, 0xfe, 0], old.as_bytes()];
        for (i, content) in broken.into_iter().enumerate() {
            folder.write(SAVE, content);
            let mut storage = folder.storage();
            let name = format!("save.broken-{}.json", i + 1);
            match storage.load_game() {
                Loaded::Broken(found) => assert_eq!(found.moved_to.as_ref(), Some(&name)),
                other => panic!("{other:?}"),
            }
            assert_eq!(fs::read(folder.0.join(name)).unwrap(), content);
            // The name is free again for new saves.
            assert_eq!(storage.load_game(), Loaded::Missing);
            storage.save_game(&game(5)).unwrap();
            storage.finish().unwrap();
        }
        folder.write(SETTINGS, b"no");
        assert!(matches!(
            folder.storage().load_settings(),
            Loaded::Broken(Broken {
                moved_to: Some(_),
                ..
            })
        ));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_overwritten() {
        let folder = Folder::new();
        // Reading a folder as a file fails without telling anything about its content.
        fs::create_dir_all(folder.0.join(SAVE)).unwrap();
        let mut storage = folder.storage();
        assert!(matches!(
            storage.load_game(),
            Loaded::Broken(Broken { moved_to: None, .. })
        ));
        assert!(storage.save_game(&game(1)).is_err());
        assert!(storage.retire_game("previous").is_err());
        assert!(folder.0.join(SAVE).is_dir());
    }

    #[test]
    fn retired_games_are_out_of_the_way() {
        let folder = Folder::new();
        let mut storage = folder.storage();
        for day in [4, 5] {
            storage.save_game(&game(day)).unwrap();
            storage.retire_game("previous").unwrap();
            assert_eq!(storage.load_game(), Loaded::Missing);
        }
        // No run ever replaces another.
        assert_eq!(
            folder.files(),
            ["save.previous-1.json", "save.previous-2.json"]
        );
        for (name, day) in [("save.previous-1.json", 4), ("save.previous-2.json", 5)] {
            let json = fs::read_to_string(folder.0.join(name)).unwrap();
            assert_eq!(
                save::from_json(&json, GENERATOR_VERSION).unwrap(),
                game(day)
            );
        }
    }

    #[test]
    fn a_failed_save_does_not_stop_the_next_one() {
        let folder = Folder::new();
        let mut storage = folder.storage();
        // The folder cannot be made while a file has its name.
        fs::write(&folder.0, b"").unwrap();
        storage.save_game(&game(1)).unwrap();
        while !storage.writing.as_ref().unwrap().is_finished() {
            thread::yield_now();
        }
        fs::remove_file(&folder.0).unwrap();
        storage.save_game(&game(2)).unwrap();
        assert_eq!(storage.load_game(), Loaded::Ready(game(2)));
    }
}
