//! Which screen is shown, and what leads from one to the next.

/// The game only runs in [`Screen::Playing`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    /// Choosing the seed of a new game.
    NewGame,
    /// Who made what is in the game.
    Credits,
    Settings(Origin),
    /// The island is being made; what follows depends on why.
    Loading(Purpose),
    /// The story before a new game.
    Intro,
    Playing,
    Paused,
    Dead,
    /// The ship gets away.
    Outro,
    Escaped,
}

/// Where the settings were opened, and return to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    MainMenu,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The view behind the main menu.
    Backdrop,
    Play,
    /// Like `Play`, with the story first.
    Story,
}

/// Something that may change the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ChooseNewGame,
    OpenCredits,
    OpenSettings,
    /// Escape, or a button that leaves the current screen.
    Back,
    /// A new or saved game was picked, and its island has to be made.
    StartGame,
    /// The same for a new game, which begins with its story.
    StartStory,
    WorldReady,
    WorldFailed,
    LostFocus,
    /// Leaves the current game.
    ToMainMenu,
    Died,
    Escaped,
}

impl Screen {
    /// The screen after `action`. Actions that make no sense on a screen change nothing.
    pub fn after(self, action: Action) -> Self {
        use Action as A;
        match (self, action) {
            (Self::MainMenu, A::ChooseNewGame) => Self::NewGame,
            (Self::MainMenu, A::OpenCredits) => Self::Credits,
            (Self::MainMenu, A::OpenSettings) => Self::Settings(Origin::MainMenu),
            (Self::Paused, A::OpenSettings) => Self::Settings(Origin::Paused),
            (Self::NewGame | Self::Credits, A::Back) => Self::MainMenu,
            (Self::Settings(Origin::MainMenu), A::Back) => Self::MainMenu,
            (Self::Settings(Origin::Paused), A::Back) => Self::Paused,
            (Self::MainMenu | Self::NewGame | Self::Dead, A::StartGame) => {
                Self::Loading(Purpose::Play)
            }
            (Self::MainMenu | Self::NewGame | Self::Dead, A::StartStory) => {
                Self::Loading(Purpose::Story)
            }
            (Self::Loading(Purpose::Story), A::WorldReady) => Self::Intro,
            (Self::Intro, A::Back) => Self::Playing,
            (Self::Loading(Purpose::Backdrop), A::WorldReady | A::WorldFailed) => Self::MainMenu,
            (Self::Loading(Purpose::Play), A::WorldReady) => Self::Playing,
            (Self::Loading(Purpose::Play | Purpose::Story), A::WorldFailed) => Self::MainMenu,
            (Self::Playing, A::Back | A::LostFocus) => Self::Paused,
            (Self::Paused, A::Back) => Self::Playing,
            (Self::Playing, A::Died) => Self::Dead,
            (Self::Playing, A::Escaped) => Self::Outro,
            (Self::Outro, A::Back) => Self::Escaped,
            (Self::Paused | Self::Dead | Self::Escaped, A::ToMainMenu) => Self::MainMenu,
            (screen, _) => screen,
        }
    }

    pub fn is_playing(self) -> bool {
        self == Self::Playing
    }

    /// Whether a game is in progress that leaving would interrupt.
    pub fn has_unfinished_game(self) -> bool {
        match self {
            Self::Intro | Self::Playing | Self::Paused | Self::Settings(Origin::Paused) => true,
            Self::MainMenu
            | Self::NewGame
            | Self::Credits
            | Self::Settings(Origin::MainMenu)
            | Self::Loading(_)
            | Self::Dead
            | Self::Outro
            | Self::Escaped => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [Screen; 14] = [
        Screen::MainMenu,
        Screen::NewGame,
        Screen::Credits,
        Screen::Settings(Origin::MainMenu),
        Screen::Settings(Origin::Paused),
        Screen::Loading(Purpose::Backdrop),
        Screen::Loading(Purpose::Play),
        Screen::Loading(Purpose::Story),
        Screen::Intro,
        Screen::Playing,
        Screen::Paused,
        Screen::Dead,
        Screen::Outro,
        Screen::Escaped,
    ];

    fn run(start: Screen, actions: &[Action]) -> Screen {
        actions.iter().fold(start, |screen, &a| screen.after(a))
    }

    #[test]
    fn a_whole_session_walks_through_the_screens() {
        use Action as A;
        let playing = run(
            Screen::Loading(Purpose::Backdrop),
            &[
                A::WorldReady,
                A::ChooseNewGame,
                A::StartStory,
                A::WorldReady,
                A::Back,
            ],
        );
        assert_eq!(playing, Screen::Playing);
        assert_eq!(run(playing, &[A::Back, A::Back]), Screen::Playing);
        assert_eq!(
            run(playing, &[A::Back, A::OpenSettings, A::Back]),
            Screen::Paused
        );
        assert_eq!(run(playing, &[A::Back, A::ToMainMenu]), Screen::MainMenu);
        assert_eq!(
            run(playing, &[A::Died, A::StartGame, A::WorldReady]),
            Screen::Playing
        );
        assert_eq!(
            run(playing, &[A::Escaped, A::Back, A::ToMainMenu]),
            Screen::MainMenu
        );
    }

    #[test]
    fn settings_return_to_where_they_were_opened() {
        for (from, back) in [
            (Screen::MainMenu, Screen::MainMenu),
            (Screen::Paused, Screen::Paused),
        ] {
            assert_eq!(run(from, &[Action::OpenSettings, Action::Back]), back);
        }
    }

    #[test]
    fn losing_focus_pauses_only_a_running_game() {
        for screen in SCREENS {
            let after = screen.after(Action::LostFocus);
            let expected = if screen.is_playing() {
                Screen::Paused
            } else {
                screen
            };
            assert_eq!(after, expected);
        }
    }

    #[test]
    fn late_events_of_a_game_do_not_leave_a_menu() {
        for screen in SCREENS.into_iter().filter(|s| !s.is_playing()) {
            assert_eq!(screen.after(Action::Died), screen);
            assert_eq!(screen.after(Action::Escaped), screen);
        }
    }

    #[test]
    fn a_failed_island_leads_to_the_menu() {
        for purpose in [Purpose::Backdrop, Purpose::Play, Purpose::Story] {
            let failed = Screen::Loading(purpose).after(Action::WorldFailed);
            assert_eq!(failed, Screen::MainMenu);
        }
    }
}
