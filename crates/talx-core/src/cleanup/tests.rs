use super::*;
use crate::marks::{heard_of, text_of};

fn style() -> Style {
    Style {
        id: "plain".into(),
        name: "Plain".into(),
        built_in: false,
        strength: Strength::Light,
        apps: vec![],
        instructions: String::new(),
        drop_final_stop: false,
        lower_case: false,
        press_enter: false,
    }
}

struct Setup {
    strength: Strength,
    style: Style,
    words: Vec<Word>,
    snippets: Vec<Snippet>,
    language: Option<&'static str>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { strength: Strength::Light, style: style(), words: vec![], snippets: vec![], language: None }
    }
}

impl Setup {
    /// Cleans, and checks the two promises the marks make.
    fn run(&self, heard: &str) -> Cleaned {
        let out = clean(heard, &self.context());
        assert_eq!(text_of(&out.marks), out.text, "marks do not give the text of {heard:?}");
        assert_eq!(heard_of(&out.marks), heard, "marks do not give the words of {heard:?}");
        for change in &out.changes {
            assert!(
                out.marks.iter().any(|m| m.change == Some(change.id)),
                "{heard:?} has a change without a mark"
            );
        }
        out
    }

    fn context(&self) -> Context<'_> {
        Context {
            strength: self.strength,
            style: &self.style,
            words: &self.words,
            snippets: &self.snippets,
            spoken_commands: true,
            language: self.language,
            clipboard: Some("{date} from the clipboard"),
        }
    }

    fn table(&self, cases: &[(&str, &str)]) {
        let wrong: Vec<String> = cases
            .iter()
            .filter_map(|(heard, wanted)| {
                let text = self.run(heard).text;
                (text != *wanted).then(|| format!("{heard:?}\n   gave {text:?}\n wanted {wanted:?}"))
            })
            .collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }
}

fn same(text: &'static str) -> (&'static str, &'static str) {
    (text, text)
}

fn word(word: &str, heard: &[&str]) -> Word {
    let heard = heard.iter().map(|h| h.to_string()).collect();
    Word { id: word.into(), word: word.into(), heard, learned: false, uses: 0, created_at: 0 }
}

fn snippet(say: &str, write: &str) -> Snippet {
    Snippet { id: say.into(), say: say.into(), write: write.into(), uses: 0, created_at: 0 }
}

#[test]
fn fillers_go_and_take_their_commas_along() {
    Setup { language: Some("en"), ..Setup::default() }.table(&[
        ("Um, let's go.", "Let's go."),
        ("Um. Let's go.", "Let's go."),
        ("um let's go", "Let's go"),
        ("We are, um, done.", "We are done."),
        ("We are um done.", "We are done."),
        ("We are done, um.", "We are done."),
        ("We bought apples, um, pears and plums.", "We bought apples pears and plums."),
        ("We bought apples, plums, um, pears and nuts.", "We bought apples, plums, pears and nuts."),
        ("Uh, um, I think so.", "I think so."),
        ("That is hard, you know, to say.", "That is hard to say."),
        ("Um", ""),
        ("Um, uh.", ""),
        same("Do you know the way?"),
        same("Take her to the ER now."),
        same("Hmm?"),
        same("I like it."),
    ]);
}

#[test]
fn a_filler_in_one_language_is_a_word_in_another() {
    for (language, heard, wanted) in [
        ("de", "Um acht Uhr kommt er.", "Um acht Uhr kommt er."),
        ("de", "Ich bin, äh, müde.", "Ich bin müde."),
        ("pt", "É um carro.", "É um carro."),
        ("fr", "Je suis, euh, fatigué.", "Je suis fatigué."),
        ("hi", "मैं उम घर जा रहा हूँ।", "मैं घर जा रहा हूँ।"),
        ("ja", "ありがとうございます。", "ありがとうございます。"),
    ] {
        let setup = Setup { language: Some(language), ..Setup::default() };
        assert_eq!(setup.run(heard).text, wanted);
    }
    // Nobody said which language, but the words do.
    Setup::default().table(&[
        same("Wir gehen um acht und er kommt auch."),
        ("We are um ready to go.", "We are ready to go."),
    ]);
}

#[test]
fn stumbles_go_and_emphasis_stays() {
    Setup { language: Some("en"), ..Setup::default() }.table(&[
        ("In the the box.", "In the box."),
        ("I, I think so.", "I think so."),
        ("I want I want to go.", "I want to go."),
        ("Can you can you send it?", "Can you send it?"),
        ("The the the box.", "The box."),
        ("We need to, to go.", "We need to go."),
        ("I wa- want to go.", "I want to go."),
        ("B-b-but why?", "But why?"),
        same("I know that that is wrong."),
        same("He had had enough."),
        same("No no, that is very very good."),
        same("I love New York New York."),
        same("Again and again."),
        same("Bye bye!"),
        same("I know, I know."),
        same("Please re-read the x-ray."),
        same("A follow-up is needed."),
    ]);
    Setup { language: Some("hi"), ..Setup::default() }
        .table(&[same("धीरे धीरे चलो।"), ("मैं मैं आ रहा हूँ।", "मैं आ रहा हूँ।")]);
    Setup { language: Some("tr"), ..Setup::default() }.table(&[same("Yavaş yavaş gel.")]);
}

#[test]
fn commands_are_followed() {
    Setup { language: Some("en"), ..Setup::default() }.table(&[
        ("Hello, new line, how are you?", "Hello,\nHow are you?"),
        ("That is all, new line, how are you?", "That is all\nHow are you?"),
        ("Hello. New line. How are you?", "Hello.\nHow are you?"),
        ("hello new line how are you", "Hello\nHow are you"),
        ("Dear Anna, new line, thank you.", "Dear Anna,\nThank you."),
        ("First point. New paragraph. Second point.", "First point.\n\nSecond point."),
        ("Are you coming question mark", "Are you coming?"),
        ("are you coming question mark yes", "Are you coming? Yes"),
        ("i am here period we can start", "I am here. We can start"),
        ("buy milk comma eggs comma bread", "Buy milk, eggs, bread"),
        ("He said, open quote, I will, close quote, and left.", "He said, \"I will\", and left."),
        ("The plan open parenthesis draft close parenthesis is here.", "The plan (draft) is here."),
        ("Let's meet Tuesday. Scratch that. Let's meet Wednesday.", "Let's meet Wednesday."),
        ("Let's meet Tuesday, scratch that, let's meet Wednesday.", "Let's meet Wednesday."),
    ]);
}

#[test]
fn ordinary_sentences_are_no_commands() {
    Setup { language: Some("en"), ..Setup::default() }.table(&[
        same("For a period of time we waited."),
        same("The trial period ends today."),
        same("They launched a new line of shoes."),
        same("Start with a new paragraph in the text."),
        same("You should scratch that itch."),
        same("The Oxford comma matters."),
        same("Colon cancer is serious."),
        same("There is a big question mark over the plan."),
        same("Tell them to press enter twice."),
        same("Press enter to go on."),
        same("I want you to stop listening to them."),
        same("Here is a quote from the book."),
    ]);
}

#[test]
fn commands_that_reach_past_the_text() {
    let setup = Setup::default();
    let enter = setup.run("See you at five. Press enter.");
    assert_eq!((enter.text.as_str(), enter.press_enter), ("See you at five.", true));
    let lone = setup.run("Press enter.");
    assert_eq!((lone.text.as_str(), lone.press_enter), ("", true));
    let scratch = setup.run("Scratch that.");
    assert_eq!((scratch.text.as_str(), scratch.scratch_previous), ("", true));
    let stop = setup.run("That was all. Stop listening.");
    assert_eq!((stop.text.as_str(), stop.stop_listening), ("That was all.", true));
    let plain = setup.run("We can start.");
    assert!(!plain.press_enter && !plain.stop_listening && !plain.scratch_previous);
}

#[test]
fn commands_in_other_languages() {
    for (language, heard, wanted) in [
        ("de", "Hallo Anna, neue Zeile, wie geht es dir?", "Hallo Anna,\nWie geht es dir?"),
        ("de", "Das ist eine neue Zeile im Text.", "Das ist eine neue Zeile im Text."),
        ("es", "Primero. Nuevo párrafo. Segundo.", "Primero.\n\nSegundo."),
        ("fr", "Bonjour, nouvelle ligne, merci.", "Bonjour,\nMerci."),
    ] {
        assert_eq!(Setup { language: Some(language), ..Setup::default() }.run(heard).text, wanted);
    }
}

#[test]
fn the_dictionary_writes_names_your_way() {
    let words = vec![
        word("Priya", &[]),
        word("kubectl", &["cube control", "cube cuddle"]),
        word("GitHub", &[]),
        word("C++", &["c plus plus"]),
        word("New York Times", &[]),
        word("Kubernetes", &[]),
        word("npm", &[]),
    ];
    let setup = Setup { language: Some("en"), words, ..Setup::default() };
    setup.table(&[
        ("Ask pria about it.", "Ask Priya about it."),
        ("Ask priya about it.", "Ask Priya about it."),
        ("Pria's plan is good.", "Priya's plan is good."),
        ("Run cube control now.", "Run kubectl now."),
        ("Run cube-control now.", "Run kubectl now."),
        ("Push it to git hub.", "Push it to GitHub."),
        ("I read the new york times.", "I read the New York Times."),
        ("Learn c plus plus today.", "Learn C++ today."),
        ("Learn C++ today.", "Learn C++ today."),
        ("We use cooper netties.", "We use Kubernetes."),
        ("Npm is slow.", "Npm is slow."),
        ("We use NPM here.", "We use npm here."),
        same("Vitamin C is good."),
        same("Write to priya@example.com or github.com/priya."),
        same("The prior plan was good."),
        same("The price is right."),
    ]);
    assert_eq!(setup.run("Pria and priya use GitHub.").used_words, ["Priya", "Priya", "GitHub"]);
}

#[test]
fn guessing_by_sound_stays_out_of_other_languages() {
    let words = vec![word("Dieter", &[]), word("Priya", &["Pria"])];
    let setup = Setup { language: Some("de"), words, ..Setup::default() };
    setup.table(&[same("Dieser Tag war gut."), ("Frag pria und dieter.", "Frag Priya und Dieter.")]);
}

#[test]
fn snippets_open_where_they_are_wanted() {
    let snippets = vec![
        snippet("my email", "ada@example.com"),
        snippet("my work email", "ada@work.example"),
        snippet("sign off", "Best,\nAda"),
        snippet("copied", "Copied: {clipboard}"),
        snippet("brb", "Be right back."),
    ];
    let setup = Setup { language: Some("en"), snippets, ..Setup::default() };
    setup.table(&[
        ("My email.", "ada@example.com"),
        ("My email", "ada@example.com"),
        ("Write to me at my email.", "Write to me at ada@example.com."),
        ("Write to me at my work email.", "Write to me at ada@work.example."),
        ("See you soon. Sign off.", "See you soon. Best,\nAda"),
        ("Copied.", "Copied: {date} from the clipboard"),
        ("Ok brb now.", "Ok Be right back. now."),
        same("My email is broken."),
        same("I checked my email today."),
        same("Did you sign off on the plan?"),
    ]);
    let used = setup.run("My email.");
    assert_eq!(used.used_snippets, ["my email"]);
    assert!(!used.has_own_words());
    assert!(setup.run("Write to me at my email.").has_own_words());
}

#[test]
fn snippets_know_the_date() {
    let setup = Setup { snippets: vec![snippet("today's date", "{date}")], ..Setup::default() };
    let text = setup.run("Today's date").text;
    assert!(text.contains(&chrono::Local::now().format("%Y").to_string()), "{text}");
}

#[test]
fn text_without_signs_gets_its_capitals() {
    Setup { language: Some("en"), ..Setup::default() }.table(&[
        ("hello there i am here. we can start", "Hello there I am here. We can start"),
        ("i'm late", "I'm late"),
        ("we met dr. smith", "We met dr. smith"),
        ("  hello   there ", "Hello there"),
        ("hello , there !", "Hello, there!"),
        same("iPhone sales are up."),
        same("example.com is down."),
        same("Open the .env file."),
        same("Hello there. friend."),
        same("你好,世界。"),
    ]);
    Setup { language: Some("fr"), ..Setup::default() }.table(&[same("Ça va ? Oui !")]);
}

#[test]
fn styles_change_only_the_ends() {
    let chat = Style { drop_final_stop: true, lower_case: true, ..style() };
    let words = vec![word("Priya", &[])];
    Setup { language: Some("en"), style: chat, words, ..Setup::default() }.table(&[
        ("See you at five.", "see you at five"),
        ("See you at five. Bring cake.", "see you at five. bring cake."),
        ("I will be there.", "I will be there"),
        ("Priya is here.", "Priya is here"),
        ("Berlin is nice.", "Berlin is nice"),
        ("Really?", "really?"),
        ("We start at 5 p.m.", "we start at 5 p.m."),
    ]);
}

#[test]
fn off_means_off() {
    let words = vec![word("Priya", &[])];
    let snippets = vec![snippet("my email", "ada@example.com")];
    let setup = Setup { strength: Strength::Off, language: Some("en"), words, snippets, ..Setup::default() };
    setup.table(&[
        same("um, the the box  is here ."),
        ("um ask priya at my email", "um ask Priya at ada@example.com"),
        ("milk new line eggs", "milk\neggs"),
        same("ask pria"),
    ]);
}

#[test]
fn nothing_to_clean() {
    let setup = Setup::default();
    for heard in ["", " ", "\n", ".", "🙂", "42"] {
        setup.run(heard);
    }
    assert_eq!(setup.run("42").text, "42");
}

#[test]
fn changes_read_well() {
    let setup = Setup { language: Some("en"), words: vec![word("Priya", &[])], ..Setup::default() };
    let line = |heard: &str| {
        let changes = setup.run(heard).changes;
        changes
            .iter()
            .map(|c| format!("{:?} {} > {} x{}", c.reason, c.before, c.after, c.count))
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert_eq!(line("Um, we are, uh, done."), "Filler Um, uh >  x2");
    assert_eq!(line("In the the box."), "Repeat the the > the x1");
    assert_eq!(line("Ask pria."), "Dictionary pria > Priya x1");
    assert_eq!(line("One, new line, two."), "Command new line > ↵ x1");
    assert_eq!(line("hello there"), "Capitals hello > Hello x1");
}

#[test]
fn a_model_answer_keeps_what_you_asked_for() {
    let setup = Setup {
        language: Some("en"),
        strength: Strength::Medium,
        style: Style { drop_final_stop: true, ..style() },
        words: vec![word("Priya", &[])],
        ..Setup::default()
    };
    let heard = "um ask pria to come at twelve no at one";
    let rules = setup.run(heard);
    let out = with_model_answer(heard, &rules, "Ask priya to come at 1.", &setup.context());
    assert_eq!(out.text, "Ask Priya to come at 1");
    assert_eq!((text_of(&out.marks), heard_of(&out.marks)), (out.text.clone(), heard.to_string()));
    let reasons: Vec<ChangeReason> = out.changes.iter().map(|c| c.reason).collect();
    assert!(reasons.contains(&ChangeReason::Dictionary), "{:?}", out.changes);
    assert_eq!(out.used_words, ["Priya"]);
}

#[test]
fn a_thousand_words_are_quick() {
    let words: Vec<Word> =
        (0..300).map(|i| word(&format!("Name{}", "abcdefghij".chars().nth(i % 10).unwrap()), &[])).collect();
    let setup = Setup { language: Some("en"), words, ..Setup::default() };
    let heard = "Um, we went to the the harbour with quillon and saw ships. ".repeat(90);
    let start = std::time::Instant::now();
    setup.run(&heard);
    // Optimised builds need a few milliseconds; this only catches work that grows out of hand.
    assert!(start.elapsed().as_millis() < 1500, "{:?}", start.elapsed());
}
