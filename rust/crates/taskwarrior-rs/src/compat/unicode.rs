//! unicode compatibility tests.
//!
//! Ported from Taskwarrior's Python suite: `unicode.test.py`.
//!
//! `test_unicode_escape1` / `test_unicode_escape2` are n/a: `U+NNNN` and
//! `\uNNNN` are expanded by Taskwarrior's CLI lexer before the description
//! reaches the task, and the library takes descriptions verbatim.

#[allow(unused_imports)]
use super::*;

// ==================================================================
// unicode.test.py :: TestUnicode
// ==================================================================

// upstream: unicode.test.py::TestUnicode::test_direct_utf8
#[test]
fn tw_test_unicode_direct_utf8() {
    let mut ctx = TestContext::new();
    let descs = [
        "Çirçös",
        "Hello world ☺",
        "¥£€¢₡₢₣₤₥₦₧₨₩₪₫₭₮₯ ",
        "Pchnąć w tę łódź jeża lub ośm skrzyń fig",
        "๏ เป็นมนุษย์สุดประเสริฐเลิศคุณค่า",
        "イロハニホヘト チリヌルヲ ワカヨタレソ ツネナラムイ ロハニホヘト チリヌルヲ ワカヨタレソ ツネナラム",
        "いろはにほへとちりぬるを",
        "D'fhuascail Íosa, Úrmhac na hÓighe Beannaithe, pór Éava agus Ádhaimh",
        "Árvíztűrő tükörfúrógép",
        "Kæmi ný öxi hér ykist þjófum nú bæði víl og ádrepa",
        "Sævör grét áðan því úlpan var ónýt",
        "Quizdeltagerne spiste jordbær med fløde, mens cirkusklovnen Wolther spillede på xylofon.",
        "Falsches Üben von Xylophonmusik quält jeden größeren Zwerg",
        "Zwölf Boxkämpfer jagten Eva quer über den Sylter Deich",
        "Heizölrückstoßabdämpfung",
        "Γαζέες καὶ μυρτιὲς δὲν θὰ βρῶ πιὰ στὸ χρυσαφὶ ξέφωτο",
        "Ξεσκεπάζω τὴν ψυχοφθόρα βδελυγμία",
    ];
    for d in descs {
        ctx.add(d, None, None, None, None);
    }
    assert_eq!(ctx.all_tasks().len(), 17);
}

// upstream: unicode.test.py::TestUnicode::test_utf8_project
#[test]
fn tw_test_unicode_project() {
    let mut ctx = TestContext::new();
    // `add project:Çirçös utf8 in project`
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "utf8 in project".to_string(),
            project: Some("Çirçös".to_string()),
            ..empty_params()
        })
        .expect("add");
    // `_get 1.project` == "Çirçös"
    assert_eq!(ctx.get(&uuid).core.project.as_deref(), Some("Çirçös"));
}

// upstream: unicode.test.py::TestUnicode::test_utf8_tag
#[test]
fn tw_test_unicode_tag() {
    let mut ctx = TestContext::new();
    // `add utf8 in tag +Zwölf`
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "utf8 in tag".to_string(),
            tags: vec!["Zwölf".to_string()],
            ..empty_params()
        })
        .expect("add");
    // `_get 1.tags` == "Zwölf"
    assert_eq!(user_tags(&ctx.get(&uuid).core.tags), vec!["Zwölf"]);
}
