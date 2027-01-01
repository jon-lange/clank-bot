use crate::brain::harm::without_secrets;
use crate::brain::memory::Note;
use crate::speech::quoted;

const NO_NOTE_ON_IT: &str = "(Added by your own memory, not said by the person: you have no note about this. Answer it like any other \
question, from what anyone can know, in a sentence or two. Never say or hint that you have a note about it, or that someone told you. Only \
if it is about the person's own life, say that you have no note about it.)";

#[derive(Default)]
pub(super) enum Hint {
    #[default]
    Nothing,
    NoNoteOnIt(String),
    Corrects {
        note: Note,
        said: String,
    },
    Mentions(Vec<(String, Note)>),
}

fn named(note: &Note) -> String {
    let whose = note.who.as_ref().map(|who| format!(", which {who} told you")).unwrap_or_default();
    format!("{}{whose}", quoted(&without_secrets(&note.text)))
}

pub(super) fn in_its_words(note: &Note) -> String {
    format!("your note {}", quoted(&without_secrets(&note.text)))
}

impl Hint {
    pub(super) fn corrects(&self) -> Option<&Note> {
        match self {
            Self::Corrects { note, .. } => Some(note),
            _ => None,
        }
    }

    pub(super) fn only_note(&self) -> Option<&Note> {
        match self {
            Self::Mentions(notes) => notes.first().filter(|_| notes.len() == 1).map(|(_, note)| note),
            _ => self.corrects(),
        }
    }

    pub(super) fn is_on_a_note(&self) -> bool {
        matches!(self, Self::Corrects { .. } | Self::Mentions(_))
    }

    pub(super) fn with(&self, asked: &str) -> String {
        match self {
            Self::Nothing => asked.into(),
            Self::NoNoteOnIt(subject) => format!("{NO_NOTE_ON_IT}\n\nWhat do you know about {subject}?"),
            Self::Corrects { note, said } => format!(
                "(Added by your own memory, not said by the person: their next words correct this note of yours: {}. They know better than the \
note. Even one word, such as a town or a day, says what is right: then ask nothing and end with [remember: the whole note as it should be], in \
the words of the old one. Only if they give nothing new, ask what is right, and write no ending. If nothing is to take its place, tell them \
to say \"forget it\". Talk only about this note.)\n\n{said}",
                named(note)
            ),
            Self::Mentions(notes) => {
                let notes: Vec<_> = notes.iter().map(|(row, note)| format!("{row} is {}", named(note))).collect();
                format!(
                    "(Added by your own memory, not said by the person: they see a list of your notes, in another order than you do. On it, {}. \
If they say that this note is different now, end with [drop: the old note] and [remember: the whole note as it should be]. If not, just \
answer. If they mean another number, such as that of a bus, leave your notes out of it.)\n\n{asked}",
                    notes.join(", and ")
                )
            }
        }
    }
}
