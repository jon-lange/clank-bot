use super::matching::{Topic, asks_to_show_it, closes, only_says_no, topic_of, turns};
use super::rows::{Row, corrects, forgets, may_mean_a_row, only_a_row, reads};
use super::{Brain, Does};
use crate::brain::keeping::{consents, orders_something_else};
use crate::brain::memory::Note;
use crate::brain::orders::asks_to_remember;
use crate::brain::topics::{asks_to_forget, has_a_word, is_question, is_yes};
use std::time::Instant;

pub(super) enum Wish {
    Open(Vec<Note>),
    Shrug,
    Keep,
    Close,
    Turn(bool),
    Read(Vec<Row>),
    Forget(Vec<Row>),
    Correct { rows: Vec<Row>, said_before: Option<String> },
    SayWhatIsRight(Note),
    Tell { topic: Topic, shows: bool },
    Mention,
}

impl Brain {
    pub(super) fn wish(&self, said: &str) -> Option<Wish> {
        self.wish_for_the_list(said)
            .or_else(|| self.wish_for_a_row(said))
            .or_else(|| self.wish_to_be_told(said))
            .or_else(|| self.says_what_is_right(said))
            .or_else(|| self.may_speak_of_a_row(said).then_some(Wish::Mention))
    }

    fn wish_for_the_list(&self, said: &str) -> Option<Wish> {
        if let Some(notes) = self.asks_to_show() {
            if is_yes(said) || consents(said) == Some(true) || asks_to_show_it(said) {
                return Some(Wish::Open(notes.clone()));
            }
            if only_says_no(said) {
                return Some(Wish::Shrug);
            }
        }
        if only_says_no(said) && (self.list.is_asking() || self.recall.asked_what_is_right.is_some()) {
            return Some(Wish::Keep);
        }
        let is_open = self.list.is_open();
        if closes(said) && (is_open || has_a_word(said, &["list", "notes"])) {
            return Some(Wish::Close);
        }
        turns(said).filter(|_| is_open).map(Wish::Turn)
    }

    fn wish_for_a_row(&self, said: &str) -> Option<Wish> {
        if !self.list.has_numbers(Instant::now()) || self.agrees_to_the_offer(said) {
            return None;
        }
        let spoke_of_one = self.list.picked().is_some() || self.recall.spoke_of.is_some();
        let is_known = |rows: &Vec<Row>| spoke_of_one || *rows != [Row::ThatOne];
        if let Some(rows) = reads(said).filter(is_known) {
            return Some(Wish::Read(rows));
        }
        if let (Some(rows), Some(does)) = (only_a_row(said), &self.recall.does) {
            return Some(match does {
                Does::Read => Wish::Read(rows),
                Does::Forget => Wish::Forget(rows),
                Does::Correct(before) => Wish::Correct { rows, said_before: Some(before.clone()) },
            });
        }
        if let Some(rows) = forgets(said).filter(|_| asks_to_forget(said)).filter(is_known) {
            let is_asked_already = self.list.is_asking() && rows == [Row::ThatOne];
            return (!is_asked_already).then_some(Wish::Forget(rows));
        }
        let rows = corrects(said).filter(|_| !only_says_no(said))?;
        let was_on_notes = self.list.is_open() || self.recall.answered || self.recall.spoke_of.is_some();
        (!rows.is_empty() || was_on_notes).then_some(Wish::Correct { rows, said_before: None })
    }

    fn wish_to_be_told(&self, said: &str) -> Option<Wish> {
        let people: Vec<_> = self.memory.notes().iter().filter_map(|note| note.who.as_deref()).collect();
        topic_of(said, &people).map(|(topic, shows)| Wish::Tell { topic, shows })
    }

    fn says_what_is_right(&self, said: &str) -> Option<Wish> {
        let note = self.recall.asked_what_is_right.clone()?;
        let is_something_else = is_question(said) || orders_something_else(said);
        let is_an_answer = !is_something_else && !asks_to_forget(said) && !only_says_no(said);
        is_an_answer.then_some(Wish::SayWhatIsRight(note))
    }

    fn may_speak_of_a_row(&self, said: &str) -> bool {
        let rows = self.list.rows(Instant::now()).unwrap_or_default();
        !rows.is_empty() && !asks_to_remember(said) && may_mean_a_row(said, rows.len())
    }
}
