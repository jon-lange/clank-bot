use crate::brain::harm::without_secrets;
use crate::brain::memory::Note;
use crate::speech::quoted;

const NO_NOTE_ON_IT: &str = "(Added by your own memory, not said by the person: you have no note about this. Answer it like any other \
question, from what anyone can know, in a sentence or two. Never say or hint that you have a note about it, or that someone told you. Only \
if it is about the person's own life, say that you have no note about it.)";

const ONLY_CLOSE: &str = "(Added by your own memory, not said by the person: these notes of yours share a word with the question, but may \
be about something else. If one answers it, use that note. If none does, leave them out, never say that you have a note or none, and answer \
like any other question, from what anyone can know, in a sentence or two. Only if it is about the person's own life or people they know, say \
that you have no note about it. The notes: ";
const MOST_CLOSE: usize = 3;

#[derive(Default)]
pub(super) enum Hint {
    #[default]
    Nothing,
    About {
        subject: String,
        close: Vec<Note>,
    },
    Corrects {
        note: Note,
        said: String,
    },
    Sees(Vec<Note>),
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

    pub(super) fn is_about_a_subject(&self) -> bool {
        matches!(self, Self::About { .. })
    }

    pub(super) fn is_on_a_note(&self) -> bool {
        matches!(self, Self::Corrects { .. } | Self::Sees(_))
    }

    pub(super) fn with(&self, asked: &str) -> String {
        match self {
            Self::Nothing => asked.into(),
            Self::About { subject, close } if close.is_empty() => {
                format!("{NO_NOTE_ON_IT}\n\nWhat do you know about {subject}?")
            }
            Self::About { subject, close } => {
                let notes: Vec<_> = close.iter().take(MOST_CLOSE).map(named).collect();
                format!("{ONLY_CLOSE}{}.)\n\nWhat do you know about {subject}?", notes.join(", and "))
            }
            Self::Corrects { note, said } => format!(
                "(Added by your own memory, not said by the person: their next words correct this note of yours: {}. They know better than the \
note. Even one word, such as a town or a day, says what is right: then ask nothing and end with [remember: the whole note as it should be], in \
the words of the old one. Only if they give nothing new, ask what is right, and write no ending. If nothing is to take its place, tell them \
to say \"forget it\". Talk only about this note.)\n\n{said}",
                named(note)
            ),
            Self::Sees(notes) => {
                let notes: Vec<_> = notes
                    .iter()
                    .enumerate()
                    .map(|(at, note)| format!("number {} is {}", at + 1, named(note)))
                    .collect();
                format!(
                    "(Added by your own memory, not said by the person: they see a list of your notes, in another order than you do. On it, {}. \
If they say that one of these is different now, end with [drop: the old note] and [remember: the whole note as it should be]. If not, just \
answer. If they mean another number, such as that of a bus, leave your notes out of it.)\n\n{asked}",
                    notes.join(", and ")
                )
            }
        }
    }
}
