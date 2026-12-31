use super::*;

#[test]
fn a_trick_is_asked_for_in_plain_words_and_never_by_accident() {
    let asked = [
        ("Flip a coin.", Trick::Toss),
        ("Hey Clank, can you flip a coin for me?", Trick::Toss),
        ("Let's flip a coin, please.", Trick::Toss),
        ("Flip a coin. Should I have pizza?", Trick::Toss),
        ("Heads or tails?", Trick::Toss),
        ("Do a coin toss.", Trick::Toss),
        ("Flip it again.", Trick::Toss),
        ("Staring contest!", Trick::Staring),
        ("I challenge you to a staring contest.", Trick::Staring),
        ("Let’s have a staring contest.", Trick::Staring),
        ("Do a kaomoji for me, please.", Trick::Faces),
        ("Show me your faces.", Trick::Faces),
        ("Make a face.", Trick::Faces),
        ("What do you do when you're bored?", Trick::Game),
        ("Show me what you do when you’re bored.", Trick::Game),
        ("What do you do when you are bored?", Trick::Game),
        ("Hey, Clank! Flip a coin. Please.", Trick::Toss),
        ("Flip another coin.", Trick::Toss),
        ("How about a coin flip?", Trick::Toss),
        ("I want to have a staring contest.", Trick::Staring),
        ("Do your faces.", Trick::Faces),
        ("Play Pong.", Trick::Pong),
        ("Can you play Pong for me?", Trick::Pong),
        ("Let's play a game of Pong.", Trick::Pong),
        ("Hit the corner!", Trick::Corner),
        ("Play the corner game, please.", Trick::Corner),
    ];
    let missed: Vec<_> = asked.iter().filter(|(said, trick)| trick_in(said) != Some(*trick)).collect();
    let others = [
        "Don't flip a coin.",
        "Why do people flip a coin before a match?",
        "I lost a staring contest yesterday.",
        "Have you ever won a staring contest?",
        "I have a staring contest tomorrow.",
        "How many faces do you know?",
        "Forget all faces.",
        "What do you do?",
        "",
        "Flip a coin and set a timer for ten minutes.",
        "Flip a coin. Can you set a timer for ten minutes?",
        "Flip a coin. Then tell me a joke.",
        "Can you flip a coin and tell me a joke?",
        "How do you flip a coin?",
        "How do you flip a coin in Python?",
        "How do I toss a coin fairly?",
        "I flip a coin when I can't decide.",
        "I toss a coin.",
        "Do you flip a coin to decide things?",
        "Do you flip a coin?",
        "I want to throw a coin in the fountain today.",
        "Heads or tails, why is it called that?",
        "Flip the coin over, what is on the back?",
        "Coin toss odds, are they really fifty fifty?",
        "Flip a coin three times.",
        "Faces.",
        "I make faces.",
        "Do you have faces?",
        "I have a staring contest.",
        "How do you play Pong?",
        "Who made Pong?",
        "I play Pong.",
        "What is in the corner?",
    ];
    let taken: Vec<_> = others.iter().filter(|said| trick_in(said).is_some()).collect();
    assert!(missed.is_empty() && taken.is_empty(), "missed: {missed:#?}, taken: {taken:#?}");
}

#[test]
fn bots_come_up_only_when_the_person_brings_them_up() {
    let bots = ["chief of staff".to_string()];
    for said in ["What are my bots doing?", "Put me through to achieve the staff.", "What did they say?"] {
        assert!(is_about_bots(said, &bots), "{said}");
    }
    for said in ["What's the capital of France?", "How are you?", "Tell me a joke.", "What do you see?"] {
        assert!(!is_about_bots(said, &bots), "{said}");
    }
}

#[test]
fn only_a_request_to_forget_is_one() {
    for said in [
        "Forget that I like tea.",
        "Hey Clank, can you forget what I said about tea?",
        "Please delete the note about my dog.",
        "I need you to forget my address",
        "I don't live in Chicago anymore, forget that.",
        "Forget that I don't like tea",
        "Yes, forget everyone.",
        "Why don't you forget Sam",
        "Can't you just forget that I like tea",
        "forget Sam",
    ] {
        assert!(asks_to_forget(said), "{said}");
    }
    for said in [
        "Don't forget I like tea.",
        "Don’t ever let me forget that I like tea",
        "Do not forget my birthday",
        "Never forget that I like tea",
        "I'll never forget that dog.",
        "I always lock the door, but I forget why",
        "Did you forget that I like tea?",
        "Why do you forget that I like tea?",
        "You always forget that I am allergic to peanuts",
        "How could you forget that I am allergic to peanuts?",
        "Why can't you forget that dog?",
        "I don't want you to ever forget that I like tea",
        "Please don't you ever go and forget that I like tea",
        "Nobody should forget I like tea",
        "There's no need to forget I like tea",
        "How do you remove a wine stain?",
        "What's the best way to remove a wine stain?",
        "I like tea",
    ] {
        assert!(!asks_to_forget(said), "{said}");
    }
}
