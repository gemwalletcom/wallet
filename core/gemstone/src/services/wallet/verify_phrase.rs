use std::fmt;

use super::model::GemSecretPhraseRow;
use super::rules::{phrase_verification_choices, phrase_verification_places, secret_phrase_rows};
use crate::models::button::GemButtonState;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemVerifyPhraseSession {
    pub expected: Vec<usize>,
    pub chips: Vec<usize>,
    pub places: Vec<usize>,
    pub verified_count: usize,
    pub is_creating: bool,
}

#[derive(Clone, PartialEq, uniffi::Record)]
pub struct GemVerifyPhraseSetup {
    pub choices: Vec<String>,
    pub session: GemVerifyPhraseSession,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct GemVerifyPhraseViewState {
    pub rows: Vec<GemSecretPhraseRow>,
    pub verified: Vec<usize>,
    pub next_index: Option<usize>,
    pub choices: Vec<usize>,
    pub is_complete: bool,
    pub button: GemButtonState,
}

impl fmt::Debug for GemVerifyPhraseSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GemVerifyPhraseSetup").field("choice_count", &self.choices.len()).field("session", &self.session).finish()
    }
}

impl GemVerifyPhraseSetup {
    pub fn new(words: Vec<String>) -> Self {
        let places = phrase_verification_places(words.len());
        let choices = places.iter().flat_map(|place| phrase_verification_choices(*place, words.len())).filter_map(|index| words.get(index).cloned()).collect();
        Self::arranged(&words, choices, places)
    }

    fn arranged(words: &[String], choices: Vec<String>, places: Vec<usize>) -> Self {
        let identity = |word: &String| words.iter().position(|candidate| candidate == word).unwrap_or(words.len());
        Self {
            session: GemVerifyPhraseSession {
                expected: words.iter().map(identity).collect(),
                chips: choices.iter().map(identity).collect(),
                places,
                verified_count: 0,
                is_creating: false,
            },
            choices,
        }
    }
}

impl GemVerifyPhraseSession {
    fn next_place(&self) -> Option<usize> {
        self.places.get(self.verified_count).copied()
    }

    fn offered(&self) -> Vec<usize> {
        let per_place = self.chips.len().checked_div(self.places.len()).unwrap_or_default();
        let start = self.verified_count * per_place;
        (start..(start + per_place).min(self.chips.len())).collect()
    }

    fn accepts(&self, choice: usize) -> bool {
        let Some(place) = self.next_place() else {
            return false;
        };
        self.offered().contains(&choice) && self.chips.get(choice) == self.expected.get(place)
    }
}

#[uniffi::export]
impl GemVerifyPhraseSession {
    pub fn on_pick(&self, choice: usize) -> Self {
        if !self.accepts(choice) {
            return self.clone();
        }
        Self {
            verified_count: self.verified_count + 1,
            ..self.clone()
        }
    }

    pub fn on_creating(&self, is_creating: bool) -> Self {
        Self { is_creating, ..self.clone() }
    }

    pub fn view_state(&self) -> GemVerifyPhraseViewState {
        let is_complete = !self.places.is_empty() && self.verified_count >= self.places.len();
        GemVerifyPhraseViewState {
            rows: secret_phrase_rows(&self.places),
            verified: self.places.iter().take(self.verified_count).copied().collect(),
            next_index: self.next_place(),
            choices: self.offered(),
            is_complete,
            button: match (self.is_creating, is_complete) {
                (true, _) => GemButtonState::Loading,
                (false, true) => GemButtonState::Enabled,
                (false, false) => GemButtonState::Disabled,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 8] = ["alpha", "beta", "gamma", "delta", "echo", "fox", "golf", "hotel"];
    const CHOICES: [&str; 8] = ["gamma", "alpha", "delta", "beta", "hotel", "golf", "fox", "echo"];

    fn setup(words: &[&str], choices: &[&str], places: &[usize]) -> GemVerifyPhraseSetup {
        let words: Vec<String> = words.iter().map(ToString::to_string).collect();
        GemVerifyPhraseSetup::arranged(&words, choices.iter().map(ToString::to_string).collect(), places.to_vec())
    }

    fn session(places: &[usize]) -> GemVerifyPhraseSession {
        setup(&WORDS, &CHOICES, places).session
    }

    #[test]
    fn test_picking_the_asked_words_in_order_completes_the_check() {
        let session = session(&[1, 6]);

        let state = session.view_state();
        assert_eq!(state.rows, vec![GemSecretPhraseRow::Pair { left: 1, right: 6 }]);
        assert_eq!(state.verified, Vec::<usize>::new());
        assert_eq!(state.next_index, Some(1));
        assert_eq!(state.choices, vec![0, 1, 2, 3]);
        assert!(!state.is_complete);

        let state = session.on_pick(3).view_state();
        assert_eq!(state.verified, vec![1]);
        assert_eq!(state.next_index, Some(6));
        assert_eq!(state.choices, vec![4, 5, 6, 7]);
        assert!(!state.is_complete);

        let state = session.on_pick(3).on_pick(5).view_state();
        assert_eq!(state.verified, vec![1, 6]);
        assert_eq!(state.next_index, None);
        assert_eq!(state.choices, Vec::<usize>::new());
        assert!(state.is_complete);
    }

    #[test]
    fn test_the_button_opens_on_completion_and_loads_while_creating() {
        let session = session(&[0]);

        assert_eq!(session.view_state().button, GemButtonState::Disabled);
        assert_eq!(session.on_pick(1).view_state().button, GemButtonState::Enabled);
        assert_eq!(session.on_pick(1).on_creating(true).view_state().button, GemButtonState::Loading);
        assert_eq!(session.on_pick(1).on_creating(true).on_creating(false).view_state().button, GemButtonState::Enabled);
    }

    #[test]
    fn test_a_wrong_word_a_word_offered_for_another_place_and_an_unknown_chip_change_nothing() {
        let session = session(&[1, 6]);

        assert_eq!(session.on_pick(1), session, "alpha is not the second word");
        assert_eq!(session.on_pick(5), session, "golf is offered for the next place");
        assert_eq!(session.on_pick(9), session, "there is no tenth chip");
        let complete = session.on_pick(3).on_pick(5);
        assert_eq!(complete.on_pick(5), complete, "nothing is asked after the last place");
    }

    #[test]
    fn test_a_repeated_word_accepts_either_of_its_chips() {
        let setup = setup(&["echo", "echo", "fox", "golf"], &["echo", "fox", "echo", "golf"], &[1]);

        assert!(setup.session.on_pick(0).view_state().is_complete);
        assert!(setup.session.on_pick(2).view_state().is_complete);
        assert!(!setup.session.on_pick(1).view_state().is_complete);
    }

    #[test]
    fn test_the_session_carries_no_words_and_the_setup_never_prints_them() {
        let setup = setup(&WORDS, &CHOICES, &[1, 6]);
        let session = setup.session.on_pick(3);

        let printed = format!("{setup:?} {session:?} {:?}", session.view_state());
        assert!(WORDS.iter().all(|word| !printed.contains(word)), "{printed}");
    }

    #[test]
    fn test_a_new_setup_offers_six_words_for_each_place_and_the_asked_word_is_among_them() {
        let words: Vec<String> = (1..=24).map(|number| number.to_string()).collect();

        let setup = GemVerifyPhraseSetup::new(words.clone());

        assert_eq!(setup.session.places.len(), 6);
        assert_eq!(setup.choices.len(), 36);
        assert_eq!(setup.session.verified_count, 0);

        let complete = setup.session.places.iter().fold(setup.session.clone(), |session, place| {
            let offered = session.view_state().choices;
            assert_eq!(offered.len(), 6);
            let choice = offered.into_iter().find(|choice| setup.choices[*choice] == words[*place]).unwrap();
            session.on_pick(choice)
        });
        assert!(complete.view_state().is_complete);
    }
}
