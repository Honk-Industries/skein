use super::*;
use crate::event::{Act, Ev, Event, PerformedAct, World};

struct EmptyWorld;
impl World for EmptyWorld {
    fn events(&self) -> Vec<Event> {
        Vec::new()
    }
    fn act(&mut self, _: Act) -> Result<PerformedAct, String> {
        Err("not supported here".into())
    }
}

fn step(verb: &str, arg: &str, out: &[&str]) -> Vec<Ev> {
    let id = format!("{verb} {arg}");
    let out = out.iter().map(|l| l.to_string()).collect();
    let end = Ev::ToolEnd {
        id: id.clone(),
        end: "ok".into(),
        how: How::Done,
        out,
        cut: 0,
        ms: 1,
        used: None,
    };
    vec![
        Ev::Tool {
            id,
            verb: verb.into(),
            arg: arg.into(),
        },
        end,
    ]
}

#[test]
fn failed_subagent_is_shown_at_every_width() {
    let mut m = swarm("Yes.");
    for a in &mut m.agents {
        a.state = if a.is_subagent() {
            State::Failed
        } else {
            State::Working
        };
        (a.last, a.name) = (
            1000,
            if a.is_subagent() {
                a.name.clone()
            } else {
                "a-name-of-24-letters-here".into()
            },
        );
    }
    m.looked = Some(1000);
    let a = m.get("t").unwrap();
    for w in 46..200 {
        let rows = compact_row(&m, a, 25, w, true);
        let row: String = rows[0].iter().map(|x| x.1.as_str()).collect();
        assert!(
            row.contains("1 subagent failed") && !row.trim_end().ends_with('·'),
            "{w}: {row:?}"
        );
        assert!(rows.len() == 1 && row_width(&rows[0]) <= w, "{w}: {rows:?}");
        assert!(
            w < 60 || row.ends_with(&clock(a.last, m.now)),
            "{w}: {row:?}"
        );
    }
}

/// A thread with `kernel`, a subagent that read a page.
fn swarm(answer: &str) -> Model {
    let url = "https://docs.example/landlock.html";
    let open = |title: &str, lead| Ev::Open {
        title: title.into(),
        role: "look".into(),
        route: "m".into(),
        reach: String::new(),
        blind: false,
        lead,
        timed: true,
    };
    let sent = Sent {
        name: "kernel".into(),
        task: "Look".into(),
        state: "finished".into(),
        sources: vec![
            ("1.txt".into(), url.into()),
            ("s1.txt".into(), String::new()),
        ],
        wrong: vec!["7.txt: there is no such page".into()],
        ..Sent::default()
    };
    let mut all = vec![("t", open("Is it inherited?", false)), ("t", Ev::Turn)];
    all.extend(
        step("sent", "1 subagent", &[])
            .into_iter()
            .map(|e| ("t", e)),
    );
    all.push((
        "t",
        Ev::Sent {
            id: "sent 1 subagent".into(),
            all: vec![sent],
        },
    ));
    all.extend([("t/kernel", open("Look", true)), ("t/kernel", Ev::Turn)]);
    let read = [
        step("opened", url, &["A child inherits them."]),
        step("ran", "grep -n child 1.txt", &["5:A child inherits them."]),
    ];
    all.extend(read.into_iter().flatten().map(|e| ("t/kernel", e)));
    all.extend([
        ("t/kernel", Ev::Text("They are (1.txt:5).".into())),
        ("t/kernel", Ev::Done),
    ]);
    all.extend([("t", Ev::Text(answer.into())), ("t", Ev::Done)]);
    let events: Vec<Event> = all
        .into_iter()
        .enumerate()
        .map(|(i, (who, ev))| Event {
            at: i as Ms,
            who: who.into(),
            ev,
        })
        .collect();
    Model::build(&EmptyWorld, &events, 1000)
}

fn pages(page: &Page) -> Vec<(String, &Target)> {
    let links = page
        .iter()
        .flat_map(|l| l.links.iter().map(move |(i, t)| (l.row[*i].1.clone(), t)));
    links
        .filter_map(|(s, t)| {
            if let Target::Link(_, t) = t {
                Some((s, &**t))
            } else {
                None
            }
        })
        .filter(|(_, t)| matches!(t, Target::Page(..)))
        .collect()
}

fn all_of(page: &Page) -> String {
    page.iter()
        .map(|l| l.row.iter().map(|x| x.1.as_str()).collect::<String>() + "\n")
        .collect()
}

#[test]
fn page_names_in_an_answer_link_to_that_page() {
    let m = swarm(
        "Yes: \"a child inherits  them\" (https://docs.example/landlock.html). See https://other.example/x too.",
    );
    let (lead, kernel) = (m.get("t").unwrap(), m.get("t/kernel").unwrap());
    // Linked by address if a subagent read it. An address that was never read isn't linked.
    let page = one_turn(lead, lead.turns()[0], 100);
    let to = Target::Page("t/kernel".into(), "1.txt".into(), 0, 0);
    assert_eq!(
        pages(&page),
        [("https://docs.example/landlock.html".to_string(), &to)]
    );
    // Linked by the file name that the subagent uses.
    let page = one_turn(kernel, kernel.turns()[0], 100);
    let to = Target::Page("t/kernel".into(), "1.txt".into(), 5, 5);
    assert_eq!(pages(&page), [("1.txt:5".to_string(), &to)]);
    // This is a web page, so it isn't compared with a local file.
    assert_eq!(missing_references(kernel, 0), Vec::<String>::new());
    assert!(has_openable_references(lead));
}

#[test]
fn wrapped_address_is_linked_in_its_first_row() {
    let m = swarm("It is https://docs.example/landlock.html.");
    let lead = m.get("t").unwrap();
    for w in [24, 34, 40, 80] {
        assert_eq!(pages(&one_turn(lead, lead.turns()[0], w)).len(), 1, "{w}");
    }
}

#[test]
fn cost_table_fits_a_narrow_window() {
    let row = |day: &str, model: &str, through: &str, settled: Option<&str>, unknown| CostRow {
        day: Some(day.into()),
        model: model.into(),
        through: through.into(),
        sum: Sum {
            settled: settled.map(str::to_string),
            unknown,
            plan: 0,
        },
    };
    let all = Costs {
        rows: vec![
            row("2026-12-25", "luna", "openrouter.ai", Some("$0.12"), 2),
            row("2026-12-26", "luna", "openrouter.ai", Some("$0.01"), 0),
            row(
                "2026-12-26",
                "web search",
                "parallel at eu.parallel.ai",
                None,
                5,
            ),
        ],
        total: Sum {
            settled: Some("$0.13".into()),
            unknown: 7,
            plan: 0,
        },
        missing: Vec::new(),
    };
    let table = "DAY         MODEL       THROUGH                     SETTLED  UNKNOWN   PLAN\n\
                 2026-12-25  luna        openrouter.ai                 $0.12        2      -\n\
                 2026-12-26  luna        openrouter.ai                 $0.01        -      -\n\
                 2026-12-26  web search  parallel at eu.parallel.ai        -        5      -\n\
                 total                                                 $0.13        7      -\n";
    assert!(
        all_of(&costs(&all, 100)).starts_with(table),
        "{}",
        all_of(&costs(&all, 100))
    );
    let rows = all_of(&costs(&all, 44));
    let head = "2026-12-25\n  luna                                 $0.12\n    openrouter.ai · 2 unknown\n2026-12-26\n  luna                                 $0.01\n    openrouter.ai\n  web search\n    parallel at eu.parallel.ai · 5 unknown\n";
    assert!(rows.starts_with(head), "{rows}");
    assert!(
        rows.contains("total                                  $0.13\n    7 unknown\n"),
        "{rows}"
    );
    assert!(!rows.contains("DAY"), "{rows}");
}

#[test]
fn table_with_only_separators_does_not_crash() {
    for text in [
        "|---|\n|---|",
        "|---|---|\n|---|---|\n|---|---|",
        "|\n|---|",
    ] {
        let m = swarm(text);
        let a = m.get("t").unwrap();
        for w in [20, 80, 200] {
            one_turn(a, a.turns()[0], w);
        }
    }
}

#[test]
fn quotation_is_searched_on_the_page_cited_next_to_it() {
    let page =
        "# Rules\n\nA child [inherits](https://docs.example/x) *all* of these rules,\nand cannot undo them.\n";
    let render = |answer: &str| {
        let m = swarm(answer);
        let pages: Pages = [(
            ("t/kernel".to_string(), "1.txt".to_string()),
            Some(SearchableText::of(page)),
        )]
        .into();
        all_of(&refs_in_app(m.get("t").unwrap(), 1000, 100, Some(&pages)))
    };
    let url = "https://docs.example/landlock.html";
    // Regardless of formatting and line breaks, and with omissions.
    for q in [
        "a child inherits all of these rules, and cannot undo them",
        "A child inherits all of … rules, and cannot undo them.",
    ] {
        let rows = render(&format!("It says “{q}” ({url})."));
        assert!(
            rows.contains("Text similar to the quotation is at line 3."),
            "{rows}"
        );
    }
    // Text that isn't on the page is not reported. All parts of a quotation have to match.
    for q in [
        "a child can undo all of these rules",
        "a child inherits all of these rules … unless it is root",
    ] {
        assert!(
            !render(&format!("It says \"{q}\" ({url}).")).contains("similar"),
            "{q}"
        );
    }
    // Compare complete words: parts of words, different numbers and different symbols don't match.
    let page = "A child is unable to write to files in this folder.\nThe limit is 15 GB for each process.\nSet the value to 20 before you start it.\nEvery rule of its parent⟦3⟧ holds for a child too.\nThe cafe\u{301} is open for every child on that day.\nIt was –20 °C on that day in the north.\nThey had a net income of -$5.2 million.\nThe price rose by .5 percent in a year.\nThe tool was written in C# for that day.\n";
    let says = |answer: &str| {
        let m = swarm(answer);
        let pages: Pages = [(
            ("t/kernel".to_string(), "1.txt".to_string()),
            Some(SearchableText::of(page)),
        )]
        .into();
        all_of(&refs_in_app(m.get("t").unwrap(), 1000, 100, Some(&pages)))
    };
    assert!(says(&format!(
        "\"every rule of its parent holds for a child\" ({url})"
    ))
    .contains("is at line 4."));
    for q in [
        "able to write to files in this folder",
        "the limit is 1.5 GB for each process",
        "set the value to -20 before you start it",
        "—————————————————————— yes",
        "the cafe is open for every child on that day",
        "it was 20 °C on that day in the north",
        "they had a net income of $5.2 million",
        "the price rose by 5 percent in a year",
        "the tool was written in C for that day",
    ] {
        assert!(
            !says(&format!("\"{q}\" ({url})")).contains("similar to the quotation"),
            "{q}"
        );
    }
    assert!(says(&format!(
        "\"it was -20 °C on that day in the north\" ({url})"
    ))
    .contains("is at line 6."));
    // In a different paragraph, the source of the quotation is unknown.
    assert!(!render(&format!(
        "\"A child inherits all of these rules\".\n\nSee {url}."
    ))
    .contains("similar"));
}

#[test]
fn partial_address_is_not_linked() {
    let base = "https://docs.example/landlock.html";
    for more in [
        "https://web.archive.org/web/2020/{U}",
        "https://evil.example/?u={U}",
        "http://evil.example/{U}",
        "```{U}\ncode\n```\n\nSee https:**//x.y** and {U}/evil here.",
    ] {
        let m = swarm(&more.replace("{U}", base));
        let a = m.get("t").unwrap();
        for w in 20..110 {
            let page = one_turn(a, a.turns()[0], w);
            assert!(pages(&page).is_empty(), "{more} at {w}: {}", all_of(&page));
        }
        assert!(
            more.starts_with('`') || !all_of(&refs_page(a, 1000, 100, true).0).contains("1.txt.\n"),
            "{more}"
        );
    }
    for more in [
        "/another/document/that-is-long.html",
        "/evil/other",
        "?x=evil",
        "5-is-another",
        ";v=2",
        ",b",
        "'s",
        "**/evil",
    ] {
        for lead in [
            "",
            "Some words before it: ",
            "Some words before it and then a few more of them: ",
        ] {
            let m = swarm(&format!("{lead}{base}{more}"));
            let a = m.get("t").unwrap();
            for w in 20..110 {
                let page = one_turn(a, a.turns()[0], w);
                assert!(
                    pages(&page).is_empty(),
                    "{lead}{more} at {w}: {}",
                    all_of(&page)
                );
            }
        }
    }
    // Closing punctuation isn't part of the address, and a link with identical text and address counts
    // once.
    for text in [
        "({U}).",
        "**{U}**",
        "\u{201c}{U}\u{201d}",
        "[the page]({U})",
        "[{U}]({U}).",
        "<{U}>, {U}/",
        "| a | b |\n|---|---|\n| x | {U} |",
    ] {
        let m = swarm(&text.replace("{U}", base));
        let a = m.get("t").unwrap();
        assert!(
            !pages(&one_turn(a, a.turns()[0], 100)).is_empty(),
            "{text}: {}",
            all_of(&one_turn(a, a.turns()[0], 100))
        );
    }
}

#[test]
fn page_opens_at_the_quoted_text() {
    let m = swarm("Another page: \"a short line and nothing more\".\n\nA 14\" screen. Yes: “a child\ninherits these, and it cannot undo them” (https://docs.example/landlock.html).");
    let a = m.get("t").unwrap();
    let text =
        "# Title\n\nA short line.\nA child inherits these,   and it cannot undo them. Ever.\n";
    let near = || Some((a, answer_citing_page(a, None, "t/kernel", "1.txt").unwrap()));
    let r = Read::of("  https://a.example/\n  as it was\n", text, (0, 0), near());
    let (page, at) = read_page(&r, 80);
    assert!(
        all_of(&page).contains("Text similar to the quotation is at line 4."),
        "{}",
        all_of(&page)
    );
    assert!(
        all_of(&page[at..].to_vec()).starts_with(" │ 4  A child inherits"),
        "{}",
        all_of(&page)
    );
    // If a line is specified, it takes precedence and quotations are ignored.
    let (page, at) = read_page(&Read::of("https://a.example/", text, (3, 3), near()), 80);
    assert!(all_of(&page[at..].to_vec()).starts_with(" │ 3  A short line."));
    assert!(!all_of(&page).contains("quotes"));
    // A line that doesn't exist is reported.
    let page = read_page(&Read::of("https://a.example/", text, (99, 99), near()), 80).0;
    assert!(
        all_of(&page).contains("There is no line 99. The last line is 4."),
        "{}",
        all_of(&page)
    );
    // An answer that doesn't cite this page has quotations from elsewhere.
    assert_eq!(answer_citing_page(a, None, "t/kernel", "2.txt"), None);
    // An inch mark isn't an opening quotation mark.
    assert!(quotes(
        "Screens of 14\" are common. It said \"no\" and a child inherits these rights always, \"yes\"."
    )
    .is_empty());
}

#[test]
fn cited_page_that_was_never_read_is_reported() {
    let m = swarm("Yes.");
    let lead = m.get("t").unwrap();
    let rows = all_of(&subagents(&m, lead, 100, 40));
    assert!(
        rows.contains("1.txt  docs.example/landlock.html")
            && rows.contains("7.txt: there is no such page"),
        "{rows}"
    );
    let kernel = m.get("t/kernel").unwrap();
    assert_eq!(
        cited_pages(kernel),
        [("t/kernel".to_string(), "1.txt".to_string())]
    );
    let render = |lines: usize| {
        let text = (lines > 0).then(|| SearchableText::of(&"x\n".repeat(lines)));
        all_of(&refs_in_app(
            kernel,
            1000,
            100,
            Some(&[(("t/kernel".to_string(), "1.txt".to_string()), text)].into()),
        ))
    };
    assert!(
        render(9).contains("1.txt:5\n    It was read and contains that line."),
        "{}",
        render(9)
    );
    assert!(render(3).contains("1.txt:5: the last line of that page is 3."));
    assert!(render(0).contains("1.txt: there is no such page."));
    let m = swarm("Also https://docs.example/never-read says so.");
    let rows = all_of(&refs_page(m.get("t").unwrap(), 1000, 100, true).0);
    assert!(
        rows.contains(
            "https://docs.example/never-read: not cited by any subagent as a page it read."
        ),
        "{rows}"
    );
    let rows = all_of(&refs_page(lead, 1000, 100, true).0);
    assert!(
        rows.contains("Read by kernel as 1.txt, but no answer cites it."),
        "{rows}"
    );
    assert!(
        rows.contains("A search result of kernel, not a page that was opened."),
        "{rows}"
    );
    assert!(
        rows.contains("kernel names 7.txt: there is no such page."),
        "{rows}"
    );
}
