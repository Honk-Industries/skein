use super::*;
use crate::event::{Act, Cost, DiffersKind, Ev, Event, PerformedAct, World};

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

/// The model of a thread named `t`, with a subagent called `kernel` that read a page.
fn swarm(answer: &str) -> Model {
    let url = "https://docs.example/landlock.html";
    let open = |title: &str, lead| Ev::Open {
        title: title.into(),
        role: "look".into(),
        route: "m".into(),
        reach: String::new(),
        blind: false,
        files: crate::event::Files::Read,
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
    // Linked by address if a subagent read it. An address that was never read is not linked.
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
    // This is a web page, so it is not compared with a local file.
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
    // On a terminal, the days are shown in the format of the system settings.
    let in_system_format = |text: &str| {
        ["2026-12-25", "2026-12-26"]
            .iter()
            .fold(text.to_string(), |text, day| {
                let shown = date::show_day(day);
                text.replace(&format!("{day}  "), &format!("{}  ", pad(&shown, 10)))
                    .replace(day, &shown)
            })
    };
    let table = "DAY         MODEL       THROUGH                     SETTLED  UNKNOWN   PLAN\n\
                 2026-12-25  luna        openrouter.ai                 $0.12        2      -\n\
                 2026-12-26  luna        openrouter.ai                 $0.01        -      -\n\
                 2026-12-26  web search  parallel at eu.parallel.ai        -        5      -\n\
                 total                                                 $0.13        7      -\n";
    let table = &in_system_format(table);
    assert!(
        all_of(&costs(&all, 100)).starts_with(table.as_str()),
        "{}",
        all_of(&costs(&all, 100))
    );
    let rows = all_of(&costs(&all, 44));
    let head = "2026-12-25\n  luna                                 $0.12\n    openrouter.ai · 2 unknown\n2026-12-26\n  luna                                 $0.01\n    openrouter.ai\n  web search\n    parallel at eu.parallel.ai · 5 unknown\n";
    let head = &in_system_format(head);
    assert!(rows.starts_with(head.as_str()), "{rows}");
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
    // These matches hold regardless of formatting, line breaks and omissions.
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
    // Text that is not on the page is not reported. All parts of a quotation have to match.
    for q in [
        "a child can undo all of these rules",
        "a child inherits all of these rules … unless it is root",
    ] {
        assert!(
            !render(&format!("It says \"{q}\" ({url}).")).contains("similar"),
            "{q}"
        );
    }
    // Compare complete words: parts of words, different numbers and different symbols do not match.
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
    // Closing punctuation is not part of the address, and a link with identical text and address
    // counts once.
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

// DESIGN.md WEB-08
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
    // A line that does not exist is reported.
    let page = read_page(&Read::of("https://a.example/", text, (99, 99), near()), 80).0;
    assert!(
        all_of(&page).contains("There is no line 99. The last line is 4."),
        "{}",
        all_of(&page)
    );
    // An answer that does not cite this page has quotations from elsewhere.
    assert_eq!(answer_citing_page(a, None, "t/kernel", "2.txt"), None);
    // An inch mark is not an opening quotation mark.
    assert!(quotes(
        "Screens of 14\" are common. It said \"no\" and a child inherits these rights always, \"yes\"."
    )
    .is_empty());
}

// DESIGN.md WEB-08
#[test]
fn cited_page_that_was_never_read_is_reported() {
    let m = swarm("Yes.");
    let lead = m.get("t").unwrap();
    let rows = all_of(&subagents(&m, lead, 100, 40, false));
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

fn open_ev(title: &str, lead: bool) -> Ev {
    Ev::Open {
        title: title.into(),
        role: "look".into(),
        route: "small-mock".into(),
        reach: "role look".into(),
        blind: false,
        files: crate::event::Files::Read,
        lead,
        timed: true,
    }
}

fn model_of(events: Vec<Event>, now: Ms) -> Model {
    Model::build(&EmptyWorld, &events, now)
}

fn row_text(rows: &[Row]) -> String {
    rows.iter()
        .map(|row| row.iter().map(|x| x.1.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn multiline_commands_preserve_lines_and_do_not_truncate_more_when_wider() {
    let four = "for f in a b; do\n    echo \"$f\"\ndone\necho done";
    for w in [60, 80, 120, 160] {
        let events = vec![
            Event {
                at: 0,
                who: "t".into(),
                ev: open_ev("Run", false),
            },
            Event {
                at: 1,
                who: "t".into(),
                ev: Ev::Turn,
            },
            Event {
                at: 2,
                who: "t".into(),
                ev: Ev::Tool {
                    id: "run".into(),
                    verb: "ran".into(),
                    arg: four.into(),
                },
            },
        ];
        let m = model_of(events, 1000);
        let rows = entry_rows(m.get("t").unwrap(), 1, w);
        let text = row_text(&rows);
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("│ $ for f in a b; do")),
            "{w}: {text}"
        );
        assert!(lines.contains(&"│       echo \"$f\""), "{w}: {text}");
        assert!(lines.contains(&"│   done"), "{w}: {text}");
        assert!(lines.contains(&"│   echo done"), "{w}: {text}");
        assert!(rows.iter().all(|row| row_width(row) <= w), "{w}: {text}");
    }
    let long =
        "grep -R \"a long pattern\" src/app/file_one.rs src/app/file_two.rs src/app/file_three.rs";
    let render = |w: usize| {
        let events = vec![
            Event {
                at: 0,
                who: "t".into(),
                ev: open_ev("Run", false),
            },
            Event {
                at: 1,
                who: "t".into(),
                ev: Ev::Turn,
            },
            Event {
                at: 2,
                who: "t".into(),
                ev: Ev::Tool {
                    id: "run".into(),
                    verb: "ran".into(),
                    arg: long.into(),
                },
            },
        ];
        let m = model_of(events, 1000);
        let rows = entry_rows(m.get("t").unwrap(), 1, w);
        let text = row_text(&rows);
        (rows, text)
    };
    let (_, narrow) = render(60);
    let (wide_rows, wide) = render(160);
    assert!(narrow.contains("grep -R"), "{narrow}");
    assert!(wide.contains(long), "{wide}");
    assert!(!wide.contains('…'), "{wide}");
    assert!(wide_rows.iter().all(|row| row_width(row) <= 160));
    let path = "a-directory/with-several-parts/and-another-part/a-file-with-a-long-name.rs";
    let events = vec![
        Event {
            at: 0,
            who: "t".into(),
            ev: open_ev("Read", false),
        },
        Event {
            at: 1,
            who: "t".into(),
            ev: Ev::Turn,
        },
        Event {
            at: 2,
            who: "t".into(),
            ev: Ev::Tool {
                id: "read".into(),
                verb: "read".into(),
                arg: path.into(),
            },
        },
    ];
    let m = model_of(events, 1000);
    for w in [60, 80, 120, 160] {
        let rows = entry_rows(m.get("t").unwrap(), 1, w);
        let text = row_text(&rows);
        if w >= 120 {
            assert!(text.contains(path), "{w}: {text}");
        }
        assert!(rows.iter().all(|row| row_width(row) <= w), "{w}: {text}");
    }
}

#[test]
fn long_heredoc_folds_after_eight_lines() {
    let heredoc = "cat > notes.txt <<'EOF'\nline 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\nEOF";
    for w in [60, 80, 120, 160] {
        let rows = tool_rows(
            "ran",
            heredoc,
            Some(("ok", How::Done)),
            1200,
            0,
            Some(5),
            w - 2,
        );
        let text = row_text(&rows);
        assert!(text.contains("cat > notes.txt <<'EOF'"), "{w}: {text}");
        assert!(text.contains("line 7"), "{w}: {text}");
        assert!(!text.contains("line 8"), "{w}: {text}");
        assert!(text.contains("… (+2 more lines)"), "{w}: {text}");
        assert_eq!(text.matches("/5").count(), 1, "{w}: {text}");
        assert!(text.contains("1.2 s"), "{w}: {text}");
        assert!(
            rows.iter().all(|row| row_width(row) <= w - 2),
            "{w}: {text}"
        );
    }
}

#[test]
fn provider_notices_use_severity_without_red() {
    let render = |ev: Ev| {
        let events = vec![
            Event {
                at: 0,
                who: "t".into(),
                ev: open_ev("Talk", false),
            },
            Event {
                at: 1,
                who: "t".into(),
                ev: Ev::Turn,
            },
            Event {
                at: 2,
                who: "t".into(),
                ev,
            },
        ];
        let m = model_of(events, 1000);
        entry_rows(m.get("t").unwrap(), 1, 100)
    };
    let info = render(Ev::Differs {
        text: "no tier was requested, but the provider reports flex".into(),
        kind: DiffersKind::Info,
    });
    let info_text = row_text(&info);
    assert!(
        info_text.contains("service tier: flex (not requested)"),
        "{info_text}"
    );
    assert!(info.iter().flatten().all(|(style, _)| *style != S::Bad));
    assert!(info
        .iter()
        .flatten()
        .any(|(style, text)| *style == S::Dim && text.contains("service tier")));
    let mismatch = render(Ev::Differs {
        text: "the fast tier was requested, but the provider reports standard".into(),
        kind: DiffersKind::Mismatch,
    });
    let mismatch_text = row_text(&mismatch);
    assert!(
        mismatch_text.contains("the fast tier was requested"),
        "{mismatch_text}"
    );
    assert!(mismatch.iter().flatten().all(|(style, _)| *style != S::Bad));
    assert!(mismatch
        .iter()
        .flatten()
        .any(|(style, text)| *style == S::Need && text.contains("the fast tier")));
    let failed = render(Ev::Failed {
        why: "wrong provider".into(),
        way: String::new(),
    });
    assert!(failed
        .iter()
        .flatten()
        .any(|(style, text)| *style == S::Bad && text.contains('×')));
}

fn live_swarm(done_second: bool) -> (Model, String, String) {
    let long_a = format!("alpha-{}", "a".repeat(29));
    let long_b = format!("beta-{}", "b".repeat(30));
    assert_eq!(long_a.chars().count(), 35);
    assert_eq!(long_b.chars().count(), 35);
    let base = 10_000;
    let sent = vec![
        Sent {
            name: long_a.clone(),
            task: "First task".into(),
            ..Sent::default()
        },
        Sent {
            name: long_b.clone(),
            task: "Second task".into(),
            ..Sent::default()
        },
    ];
    let mut events = vec![
        Event {
            at: base,
            who: "lead".into(),
            ev: open_ev("Start work", false),
        },
        Event {
            at: base,
            who: "lead".into(),
            ev: Ev::Turn,
        },
        Event {
            at: base + 100,
            who: "lead".into(),
            ev: Ev::Tool {
                id: "sent".into(),
                verb: "sent".into(),
                arg: "2 subagents".into(),
            },
        },
        Event {
            at: base + 100,
            who: "lead".into(),
            ev: Ev::Sent {
                id: "sent".into(),
                all: sent,
            },
        },
    ];
    for (i, name) in [&long_a, &long_b].iter().enumerate() {
        let who = format!("lead/{name}");
        let at = base + 200 + i as u64 * 100;
        events.push(Event {
            at,
            who: who.clone(),
            ev: open_ev("task", true),
        });
        events.push(Event {
            at,
            who: who.clone(),
            ev: Ev::Turn,
        });
        events.push(Event {
            at: at + 10,
            who: who.clone(),
            ev: Ev::Request {
                id: format!("r{i}"),
                owed: true,
            },
        });
        let amount = if i == 0 {
            1_000_000_000_000
        } else {
            500_000_000_000
        };
        events.push(Event {
            at: at + 20,
            who: who.clone(),
            ev: Ev::Reply {
                id: format!("r{i}"),
                cost: Cost::Settled(amount),
                tin: None,
                cached: None,
                written: None,
                tout: None,
            },
        });
        if done_second && i == 1 {
            events.push(Event {
                at: at + 30,
                who: who.clone(),
                ev: Ev::Done,
            });
        }
    }
    let model = model_of(events, base + 12_500);
    (model, long_a, long_b)
}

#[test]
fn live_subagents_show_count_spend_and_elapsed_time() {
    let (m, _, _) = live_swarm(false);
    let activity = doing(&m, m.get("lead").unwrap());
    assert!(
        activity.contains("waiting for 2 of 2 subagents"),
        "{activity}"
    );
    assert!(activity.contains("$1.50"), "{activity}");
    assert!(activity.contains("12.3 s"), "{activity}");
    let (done_m, _, _) = live_swarm(true);
    let done_activity = doing(&done_m, done_m.get("lead").unwrap());
    assert!(
        done_activity.contains("waiting for 1 of 2 subagents"),
        "{done_activity}"
    );
    assert!(done_activity.contains("$1.50"), "{done_activity}");
    let (m, long_a, _) = live_swarm(false);
    let lead = m.get("lead").unwrap();
    for w in [60, 80, 120, 160] {
        let rows = at_work(&m, lead, w, 10);
        let text = row_text(&rows);
        assert!(rows.iter().all(|row| row_width(row) <= w), "{w}: {text}");
        assert!(text.contains("12.3 s"), "{w}: {text}");
        if w >= 80 {
            assert!(text.contains("$1.00"), "{w}: {text}");
            assert!(text.contains("$0.50"), "{w}: {text}");
        }
        if w >= 120 {
            assert!(text.contains("small-mock"), "{w}: {text}");
            assert!(text.contains(&long_a), "{w}: {text}");
        } else {
            assert!(!text.contains(&long_a), "{w}: {text}");
        }
    }
    for w in [80, 120, 160] {
        let rows = now_rows(&m, lead, w, 10, None);
        let text = row_text(&rows);
        assert!(text.contains("12.3 s"), "{w}: {text}");
        assert!(rows.iter().all(|row| row_width(row) <= w), "{w}: {text}");
    }
}

#[test]
fn sent_rows_use_dynamic_names_and_show_durations() {
    let long_a = format!("alpha-{}", "a".repeat(29));
    let long_b = format!("beta-{}", "b".repeat(30));
    let sent = vec![
        Sent {
            name: long_a.clone(),
            task: "First".into(),
            state: "finished".into(),
            model: "small-mock".into(),
            requests: 2,
            cost: "$0.25".into(),
            duration_ms: Some(1500),
            ..Sent::default()
        },
        Sent {
            name: long_b.clone(),
            task: "Second".into(),
            state: "failed".into(),
            why: Some("its source needs a membership".into()),
            model: "small-mock".into(),
            requests: 1,
            cost: "$0.10".into(),
            duration_ms: Some(250),
            ..Sent::default()
        },
    ];
    for w in [80, 120, 160] {
        let rows = sent_rows(&sent, 0, w);
        let text = row_text(&rows);
        assert!(rows.iter().all(|row| row_width(row) <= w), "{w}: {text}");
        assert!(
            text.contains("failed: its source needs a membership"),
            "{w}: {text}"
        );
        assert!(text.contains("1.5 s"), "{w}: {text}");
        assert!(text.contains("250 ms"), "{w}: {text}");
        if w >= 120 {
            assert!(text.contains(&long_a), "{w}: {text}");
            assert!(text.contains(&long_b), "{w}: {text}");
        } else {
            assert!(!text.contains(&long_a), "{w}: {text}");
        }
    }
}

#[test]
fn subagents_page_keeps_failure_reasons_under_height_pressure() {
    let base = 1000;
    let names = ["first", "second", "third"];
    let reasons = [
        "its source needs a membership",
        "the provider refused the request",
        "the page was removed",
    ];
    let sent: Vec<Sent> = names
        .iter()
        .zip(reasons)
        .map(|(name, reason)| Sent {
            name: (*name).into(),
            task: format!("Task for {name}"),
            state: "failed".into(),
            why: Some((*reason).into()),
            model: "small-mock".into(),
            requests: 1,
            cost: "$0.10".into(),
            duration_ms: Some(300),
            ..Sent::default()
        })
        .collect();
    let mut events = vec![
        Event {
            at: base,
            who: "lead".into(),
            ev: open_ev("Lead", false),
        },
        Event {
            at: base,
            who: "lead".into(),
            ev: Ev::Turn,
        },
        Event {
            at: base + 10,
            who: "lead".into(),
            ev: Ev::Tool {
                id: "sent".into(),
                verb: "sent".into(),
                arg: "3 subagents".into(),
            },
        },
        Event {
            at: base + 10,
            who: "lead".into(),
            ev: Ev::Sent {
                id: "sent".into(),
                all: sent,
            },
        },
    ];
    for (i, (name, reason)) in names.iter().zip(reasons).enumerate() {
        let who = format!("lead/{name}");
        let at = base + 20 + i as u64 * 10;
        events.push(Event {
            at,
            who: who.clone(),
            ev: open_ev("Task", true),
        });
        events.push(Event {
            at,
            who: who.clone(),
            ev: Ev::Turn,
        });
        events.push(Event {
            at: at + 5,
            who: who.clone(),
            ev: Ev::Failed {
                why: (*reason).into(),
                way: String::new(),
            },
        });
    }
    let m = model_of(events, base + 1000);
    let lead = m.get("lead").unwrap();
    for height in [6, 10, 20] {
        let page = subagents(&m, lead, 60, height, false);
        let text = all_of(&page);
        for reason in reasons {
            assert!(text.contains(reason), "height {height}: {text}");
        }
    }
}

#[test]
fn labelled_never_glues_a_long_label_to_its_value() {
    for label in [
        "12345678901234567890",
        "a-label-that-is-even-longer-than-twenty",
    ] {
        let rows = labelled(label, "value", S::Plain, 80);
        let first = &rows[0];
        assert_eq!(display_width(&first[0].1), 22, "{label}: {:?}", first[0].1);
        assert!(first[0].1.ends_with(' '), "{label}: {:?}", first[0].1);
        let text: String = first.iter().map(|x| x.1.as_str()).collect();
        assert!(text.contains(" value"), "{label}: {text:?}");
    }
}

#[test]
fn wide_row_keeps_two_spaces_between_name_and_words() {
    let who = [
        vec![p(S::Plain, "n".repeat(40))],
        vec![p(S::Plain, "working")],
    ];
    let words = vec![vec![p(S::Plain, "what it says")]];
    let rows = wide_row(who, words, Vec::new(), 20, 100);
    let text: String = rows[0].iter().map(|x| x.1.as_str()).collect();
    let before = &text[..text.find("what it says").unwrap()];
    assert!(before.ends_with("  "), "{text:?}");
    assert_eq!(display_width(before), 20, "{text:?}");
}

#[test]
fn stats_drops_columns_progressively_and_keeps_seven_days() {
    let period = |name: &str| (name.to_string(), Usage::default());
    let all = Stats {
        periods: vec![period("today"), period("7d"), period("30d"), period("all")],
        ..Stats::default()
    };
    let m = model_of(Vec::new(), 1000);
    let wide = all_of(&stats(&all, &m, 36));
    assert!(
        wide.contains("TODAY") && wide.contains("7D") && wide.contains("ALL"),
        "{wide}"
    );
    assert!(!wide.contains("30D"), "{wide}");
    let narrow = all_of(&stats(&all, &m, 31));
    assert!(
        narrow.contains("TODAY") && narrow.contains("ALL"),
        "{narrow}"
    );
    assert!(!narrow.contains("7D"), "{narrow}");
}

fn mcp_fixture() -> crate::event::McpPage {
    use crate::event::{McpPage, McpServerView, McpToolView};
    McpPage {
        servers: vec![
            McpServerView {
                name: "lookup".into(),
                command: "/usr/local/bin/mcp-mock".into(),
                args: vec!["--safe".into(), "--read-only".into()],
                env_allow: vec!["MCP_LOG_LEVEL".into()],
                approved: true,
                timeout_seconds: 30,
                max_output_bytes: 16_384,
                about: Some("Reads a local index without network access.".into()),
                tools: vec![
                    McpToolView {
                        name: "search_docs".into(),
                        description: "Search the local documentation index.".into(),
                        input_schema: Default::default(),
                    },
                    McpToolView {
                        name: "fetch_doc".into(),
                        description: "Fetch one local document by identifier.".into(),
                        input_schema: Default::default(),
                    },
                ],
                attached_roles: vec!["look".into(), "explore".into()],
            },
            McpServerView {
                name: "pending".into(),
                command: "/opt/tools/pending-mcp".into(),
                args: Vec::new(),
                env_allow: Vec::new(),
                approved: false,
                timeout_seconds: 10,
                max_output_bytes: 4096,
                about: None,
                tools: Vec::new(),
                attached_roles: Vec::new(),
            },
        ],
        ignored_project_configs: vec![".mcp.json".into()],
    }
}

#[test]
fn mcp_page_is_readable_without_overflow() {
    let data = mcp_fixture();
    for width in [80, 96, 120, 160] {
        let page = mcp_page(&data, Some(&Target::McpServer("lookup".into())), width);
        let text = all_of(&page);
        assert!(
            page.iter().all(|line| row_width(&line.row) <= width),
            "{width}: {text}"
        );
        assert!(text.contains("MCP servers"), "{width}: {text}");
        assert!(text.contains("2 servers"), "{width}: {text}");
        assert!(
            text.contains("local stdio only") && text.contains("zero-network Seatbelt sandbox"),
            "{width}: {text}"
        );
        assert!(
            text.contains("Project MCP configs are ignored") && text.contains(".mcp.json"),
            "{width}: {text}"
        );
        assert!(
            text.contains("lookup") && text.contains("approved"),
            "{width}: {text}"
        );
        assert!(
            text.contains("pending") && text.contains("unapproved"),
            "{width}: {text}"
        );
        assert!(text.contains("2 tools"), "{width}: {text}");
        assert!(text.contains("roles: look, explore"), "{width}: {text}");
        assert!(text.contains("not attached"), "{width}: {text}");
        assert!(
            text.contains("command: /usr/local/bin/mcp-mock"),
            "{width}: {text}"
        );
        assert!(text.contains("--safe --read-only"), "{width}: {text}");
        assert!(text.contains("env_allow: MCP_LOG_LEVEL"), "{width}: {text}");
        assert!(text.contains("timeout: 30 s"), "{width}: {text}");
        assert!(text.contains("max_output: 16384 bytes"), "{width}: {text}");
        assert!(
            text.contains("about: Reads a local index"),
            "{width}: {text}"
        );
        assert!(
            text.contains("attached roles: look, explore"),
            "{width}: {text}"
        );
        assert!(text.contains("search_docs"), "{width}: {text}");
        let right_flat = text
            .lines()
            .filter_map(|line| line.split_once("│").map(|(_, right)| right).or(Some(line)))
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            right_flat.contains("Search the local documentation index."),
            "{width}: {text}"
        );
        assert!(text.contains("fetch_doc"), "{width}: {text}");
        assert!(
            right_flat.contains("a approve · d discover · r revoke · e attach in /role"),
            "{width}: {text}"
        );
        let targets: Vec<&Target> = page.iter().filter_map(|line| line.to.as_ref()).collect();
        assert!(targets.contains(&&Target::McpServer("lookup".into())));
        assert!(targets.contains(&&Target::McpServer("pending".into())));

        let pending = mcp_page(&data, Some(&Target::McpServer("pending".into())), width);
        let pending_text = all_of(&pending);
        assert!(
            pending.iter().all(|line| row_width(&line.row) <= width),
            "{width}: {pending_text}"
        );
        assert!(
            pending_text.contains("attached roles: (none)"),
            "{width}: {pending_text}"
        );
        assert!(
            pending_text.contains("tools: none discovered yet"),
            "{width}: {pending_text}"
        );
        assert!(
            !pending_text.contains("Reads a local index"),
            "{width}: {pending_text}"
        );
    }
}

#[test]
fn mcp_page_empty_and_ignored_config_warning() {
    use crate::event::McpPage;
    let data = McpPage {
        servers: Vec::new(),
        ignored_project_configs: vec![".mcp.json".into()],
    };
    for width in [80, 96, 120, 160] {
        let page = mcp_page(&data, None, width);
        let text = all_of(&page);
        assert!(
            page.iter().all(|line| row_width(&line.row) <= width),
            "{width}: {text}"
        );
        assert!(text.contains("MCP servers"), "{width}: {text}");
        assert!(text.contains("0 servers"), "{width}: {text}");
        assert!(
            text.contains("Project MCP configs are ignored") && text.contains(".mcp.json"),
            "{width}: {text}"
        );
        assert!(
            text.contains("No local stdio MCP servers configured."),
            "{width}: {text}"
        );
        assert!(
            text.contains("skein mcp add NAME COMMAND [ARG...]"),
            "{width}: {text}"
        );
        assert!(!text.contains('│'), "{width}: {text}");
    }
}

#[test]
fn mcp_none_sentinel_clears_and_toggles_cleanly() {
    let setting = crate::event::Setting {
        group: "Capabilities".into(),
        key: "mcp".into(),
        label: "MCP servers".into(),
        description: "Local stdio MCP servers.".into(),
        current_value: "none".into(),
        many: true,
        choices: vec![
            crate::event::SettingChoice {
                value: "none".into(),
                description: "no MCP servers".into(),
                on: true,
                ..Default::default()
            },
            crate::event::SettingChoice {
                value: "demo".into(),
                description: "approved · 1 tool".into(),
                on: false,
                ..Default::default()
            },
        ],
        reset: None,
    };
    let mut pending = std::collections::BTreeMap::new();
    pending.insert("mcp".into(), "demo".into());
    let rows = setting_details(&setting, &pending, 80);
    let text = row_text(&rows);
    assert!(text.contains("[ ] none"), "{text}");
    assert!(text.contains("[x] demo"), "{text}");
    pending.insert("mcp".into(), "none".into());
    let rows = setting_details(&setting, &pending, 80);
    let text = row_text(&rows);
    assert!(text.contains("[x] none"), "{text}");
    assert!(text.contains("[ ] demo"), "{text}");
}

#[test]
fn role_two_column_separator_has_space_on_both_sides() {
    let role_page = crate::event::RolePage {
        settings: vec![crate::event::Setting {
            group: "Group".into(),
            key: "k".into(),
            label: "12345678901234567890".into(),
            current_value: "value".into(),
            ..Default::default()
        }],
        is_user_role: true,
        ..Default::default()
    };
    let page = role("test", &role_page, None, 120, &Default::default(), None);
    let text = all_of(&page);
    let mut seen = false;
    for line in text.lines() {
        if let Some(pos) = line.find('│') {
            seen = true;
            let before = &line[..pos];
            let after = &line[pos + '│'.len_utf8()..];
            assert!(before.ends_with(' '), "{line:?}");
            assert!(after.starts_with(' '), "{line:?}");
            assert_eq!(display_width(before), 61, "{line:?}");
        }
    }
    assert!(seen, "{text}");
    let setting_line = text.lines().find(|line| line.contains("value")).unwrap();
    let start = setting_line.find("value").unwrap();
    assert_eq!(
        display_width(&setting_line[..start]),
        22,
        "{setting_line:?}"
    );
}

fn role_fixture() -> crate::event::RolePage {
    use crate::event::{RolePage, Setting, SettingChoice, SettingReset};
    let choice = |value: &str, on: bool, removes_from: &[&str]| SettingChoice {
        value: value.into(),
        sets: Some(value.into()),
        description: format!("uses {value}"),
        on,
        extends: None,
        removes_from: removes_from.iter().map(|s| (*s).to_string()).collect(),
        readiness: crate::event::Readiness::Unknown,
        readiness_note: None,
    };
    let setting = |group: &str,
                   key: &str,
                   label: &str,
                   current_value: &str,
                   choices: Vec<SettingChoice>|
     -> Setting {
        Setting {
            group: group.into(),
            key: key.into(),
            label: label.into(),
            description: format!("Description of {label}."),
            current_value: current_value.into(),
            choices,
            reset: None,
            many: false,
        }
    };
    let mut routes = setting(
        "Lead & Models",
        "routes",
        "Allowed models",
        "deepseek, mistral-5-flash",
        vec![
            choice("deepseek", true, &["Worker models"]),
            choice("mistral-5-flash", true, &[]),
            choice("neon", false, &[]),
        ],
    );
    routes.many = true;
    routes.reset = Some(SettingReset {
        value: "deepseek".into(),
        extends: None,
    });
    let default = setting(
        "Lead & Models",
        "default",
        "Lead model",
        "deepseek",
        vec![
            choice("deepseek", true, &[]),
            choice("mistral-5-flash", false, &[]),
            choice("neon", false, &[]),
        ],
    );
    let mut subagents = setting(
        "Delegation",
        "subagents",
        "Worker models",
        "deepseek, mistral-5-flash",
        vec![
            choice("deepseek", true, &[]),
            choice("mistral-5-flash", true, &[]),
            choice("neon", false, &[]),
        ],
    );
    subagents.many = true;
    let files = setting(
        "Capabilities",
        "files",
        "Local files",
        "can read this directory",
        vec![
            choice("none", false, &[]),
            choice("read", true, &[]),
            choice("change", false, &[]),
        ],
    );
    let web = setting(
        "Capabilities",
        "web",
        "Web pages",
        "off",
        vec![choice("off", true, &[]), choice("on", false, &[])],
    );
    let search = setting(
        "Capabilities",
        "search",
        "Web search",
        "not configured",
        Vec::new(),
    );
    let mut minutes = setting(
        "Limits & Spending",
        "minutes",
        "Time limit",
        "20 minutes",
        vec![
            choice("5", false, &[]),
            choice("10", false, &[]),
            choice("20", true, &[]),
        ],
    );
    minutes.reset = Some(SettingReset {
        value: "10 minutes".into(),
        extends: None,
    });
    RolePage {
        facts: vec![("for".into(), "Tests a role".into())],
        prompt: "Be brief.".into(),
        settings: vec![routes, default, subagents, files, web, search, minutes],
        followers: vec!["review".into()],
        is_user_role: true,
        project: false,
        thread: false,
        inherits: Some("look".into()),
        prompt_source: "built-in".into(),
    }
}

#[test]
fn role_editor_is_readable_at_narrow_and_wide_widths() {
    let role_page = role_fixture();
    let editing = |key: &'static str, cursor: usize, typed: &'static str| RoleEditing {
        key,
        cursor,
        typed,
        note: None,
    };
    for width in [96, 120, 160] {
        let page = role(
            "test",
            &role_page,
            Some(&Target::Set("routes".into())),
            width,
            &Default::default(),
            Some(editing("routes", 0, "")),
        );
        let text = all_of(&page);
        assert!(text.contains("Role test"), "{width}: {text}");
        assert!(text.contains("inherits look"), "{width}: {text}");
        assert!(text.contains("(built-in prompt)"), "{width}: {text}");
        assert!(text.contains("applies to new threads"), "{width}: {text}");
        assert!(
            text.contains("Web search") && text.contains("not configured — Enter to set up"),
            "{width}: {text}"
        );
        assert!(text.contains('│'), "{width}: {text}");
        assert!(
            text.contains('›') && text.contains("[x] deepseek"),
            "{width}: {text}"
        );
        assert!(
            text.replace('\n', " ")
                .contains("Removing deepseek also removes it from Worker models"),
            "{width}: {text}"
        );
        assert!(
            text.contains("Source & Files")
                && text.contains("Edit prompt (e)")
                && text.contains("Edit JSON (E)"),
            "{width}: {text}"
        );
        assert!(
            page.iter().all(|line| row_width(&line.row) <= width),
            "{width}: {text}"
        );
    }
    // A narrow window shows only the edited setting, at full width.
    let page = role(
        "test",
        &role_page,
        Some(&Target::Set("routes".into())),
        80,
        &Default::default(),
        Some(editing("routes", 0, "")),
    );
    let text = all_of(&page);
    assert!(text.contains("Allowed models"), "{text}");
    assert!(text.contains("Description of Allowed models."), "{text}");
    assert!(
        text.contains('›') && text.contains("[x] deepseek"),
        "{text}"
    );
    assert!(
        text.contains("Removing deepseek also removes it from Worker models"),
        "{text}"
    );
    assert!(
        text.contains("← / Esc done") && text.contains("Space/Enter toggle"),
        "{text}"
    );
    assert!(!text.contains("Source & Files"), "{text}");
    assert!(!text.contains(" │ "), "{text}");
    assert!(page.iter().all(|line| row_width(&line.row) <= 80), "{text}");
    // Numeric settings show an inline number entry.
    let page = role(
        "test",
        &role_page,
        Some(&Target::Set("minutes".into())),
        80,
        &Default::default(),
        Some(editing("minutes", 2, "7")),
    );
    let text = all_of(&page);
    assert!(text.contains("[ 7▏ ]"), "{text}");
    assert!(text.contains("Time limit"), "{text}");
    // The always-visible search setting explains how to configure it.
    let page = role(
        "test",
        &role_page,
        Some(&Target::Set("search".into())),
        80,
        &Default::default(),
        Some(editing("search", 0, "")),
    );
    let text = all_of(&page);
    assert!(
        text.contains("~/.config/skein/search/parallel.json"),
        "{text}"
    );
    let flattened = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flattened.contains("Press Enter to run guided Parallel search setup (EU ZDR default, 0600 key file, optional test query)."),
        "{text}"
    );
    // A project role is read-only.
    let project = crate::event::RolePage {
        project: true,
        ..role_fixture()
    };
    let text = all_of(&role(
        "notes",
        &project,
        None,
        120,
        &Default::default(),
        None,
    ));
    assert!(text.contains("Role notes"), "{text}");
    assert!(text.contains("project role · read-only"), "{text}");
    assert!(!text.contains("Edit JSON"), "{text}");
}

#[test]
fn role_editor_choices_show_readiness_badges_and_notes() {
    use crate::event::{Readiness, Setting, SettingChoice};
    let choice = |value: &str, readiness, note: Option<&str>| SettingChoice {
        value: value.into(),
        sets: Some(value.into()),
        description: format!("uses {value}"),
        on: false,
        extends: None,
        removes_from: Vec::new(),
        readiness,
        readiness_note: note.map(str::to_string),
    };
    let setting = Setting {
        group: "Lead & Models".into(),
        key: "routes".into(),
        label: "Allowed models".into(),
        description: "The models that a thread can use.".into(),
        current_value: "good".into(),
        many: true,
        reset: None,
        choices: vec![
            choice("good", Readiness::Ready, None),
            choice(
                "remote",
                Readiness::UnverifiableOffline,
                Some("network access is not checked offline"),
            ),
            choice(
                "broken",
                Readiness::NotReady,
                Some("the key file is missing"),
            ),
        ],
    };
    let page = crate::event::RolePage {
        settings: vec![setting.clone()],
        is_user_role: true,
        ..Default::default()
    };
    let details = all_of(&role(
        "test",
        &page,
        Some(&Target::Set("routes".into())),
        140,
        &Default::default(),
        None,
    ));
    assert!(details.contains("good  ready"), "{details}");
    assert!(
        details.contains("remote  ready (offline unchecked)"),
        "{details}"
    );
    assert!(
        details.contains("network access is not checked offline"),
        "{details}"
    );
    assert!(
        details.contains("broken  not ready: the key file is missing"),
        "{details}"
    );
    let edit = RoleEditing {
        key: "routes",
        cursor: 1,
        typed: "",
        note: None,
    };
    let editing = all_of(&role(
        "test",
        &page,
        Some(&Target::Set("routes".into())),
        80,
        &Default::default(),
        Some(edit),
    ));
    assert!(
        editing.contains("remote  ready (offline unchecked)"),
        "{editing}"
    );
    assert!(
        editing.contains("network access is not checked offline"),
        "{editing}"
    );
    assert!(
        editing.contains("broken  not ready: the key file is missing"),
        "{editing}"
    );
    let rows = setting_details(&setting, &Default::default(), 100);
    let text: String = rows
        .iter()
        .map(|row| row.iter().map(|(_, t)| t.as_str()).collect::<String>() + "\n")
        .collect();
    assert!(text.contains("good  ready"), "{text}");
    assert!(
        text.contains("broken  not ready: the key file is missing"),
        "{text}"
    );
}

#[test]
fn url_detection_ignores_plain_text_and_finds_common_url_forms() {
    assert!(crate::event::has_url("Open https://example.com now"));
    assert!(crate::event::has_url("HTTP://EXAMPLE.COM/path"));
    assert!(crate::event::has_url("visit www.Example.com"));
    assert!(!crate::event::has_url(
        "Explain example.com without a scheme"
    ));
    assert!(!crate::event::has_url("What is the capital of France?"));
}

#[test]
fn role_pending_summary_is_human_readable() {
    let role_page = role_fixture();
    let mut pending = std::collections::BTreeMap::new();
    pending.insert("default".into(), "neon".into());
    pending.insert("subagents".into(), "deepseek,mistral-5-flash".into());
    pending.insert("web".into(), "on".into());
    assert_eq!(
        pending_summary(&role_page, &pending),
        "Pending: Lead model → neon, Worker models → deepseek, mistral-5-flash, Web pages → on"
    );
}

#[test]
fn view_notice_is_shown_in_header_and_status_line() {
    let notice = "no local files here (home directory excluded; web subagents only)";
    let events = vec![
        Event {
            at: 0,
            who: "t".into(),
            ev: Ev::Open {
                title: "Look".into(),
                role: "role research".into(),
                route: "mock-local · on this computer".into(),
                reach: "role research · no file access".into(),
                blind: true,
                files: crate::event::Files::Read,
                lead: false,
                timed: true,
            },
        },
        Event {
            at: 1,
            who: "t".into(),
            ev: Ev::Turn,
        },
        Event {
            at: 2,
            who: "t".into(),
            ev: Ev::Moved {
                what: "notice",
                now: String::new(),
                reach: "role research · no file access".into(),
                blind: true,
                files: crate::event::Files::Read,
                view_notice: Some(notice.into()),
            },
        },
    ];
    let m = model_of(events, 1000);
    let agent = m.get("t").unwrap();
    assert_eq!(agent.view_notice.as_deref(), Some(notice));
    let header = row_text(&head(&m, agent, "mock-local · on this computer", 78));
    assert!(header.contains("role research"), "{header}");
    assert!(header.contains(notice), "{header}");
    for rows in [1, 2, 4] {
        let status = row_text(&status_line(&m, agent, 78, rows, true));
        assert!(status.contains(notice), "{rows}: {status}");
        assert!(status.contains("mock-local"), "{rows}: {status}");
    }
}

#[test]
fn not_sent_closes_pending_request_without_billing_or_unknown_cost() {
    let events = vec![
        Event {
            at: 0,
            who: "t".into(),
            ev: Ev::Open {
                title: "Check".into(),
                role: "role look".into(),
                route: "mock · metered".into(),
                reach: "role look · can read".into(),
                blind: false,
                files: crate::event::Files::Read,
                lead: false,
                timed: true,
            },
        },
        Event {
            at: 1,
            who: "t".into(),
            ev: Ev::Turn,
        },
        Event {
            at: 2,
            who: "t".into(),
            ev: Ev::Request {
                id: "req-1".into(),
                owed: true,
            },
        },
        Event {
            at: 3,
            who: "t".into(),
            ev: Ev::NotSent("req-1".into()),
        },
        Event {
            at: 4,
            who: "t".into(),
            ev: Ev::Failed {
                why: "nothing was sent: local preflight failed".into(),
                way: String::new(),
            },
        },
        Event {
            at: 5,
            who: "t".into(),
            ev: Ev::Stopped {
                by_user: false,
                why: "local rejection limit".into(),
            },
        },
    ];
    let m = model_of(events, 1000);
    let agent = m.get("t").unwrap();
    assert_eq!(agent.spend.open, 0);
    assert_eq!(agent.spend.owed, 0);
    assert_eq!(agent.spend.unknown, 0);
    assert_eq!(agent.spend.plan, 0);
    assert_eq!(agent.spend.settled, 0);
    assert_eq!(cost(&agent.spend), "no cost yet");
}

fn tool(verb: &str, arg: &str, out: &[&str], cut: u64, how: How) -> Vec<Ev> {
    let id = format!("{verb} {arg}");
    vec![
        Ev::Tool {
            id: id.clone(),
            verb: verb.into(),
            arg: arg.into(),
        },
        Ev::ToolEnd {
            id,
            end: if how.is_ok() {
                "ok".into()
            } else {
                "failed".into()
            },
            how,
            out: out.iter().map(|line| line.to_string()).collect(),
            cut,
            ms: 1,
            used: None,
        },
    ]
}

#[test]
fn detail_numbers_skip_quiet_and_short_tools_and_link_to_entry_indices() {
    let long = format!("echo {}", "x".repeat(60));
    let mut evs = vec![open_ev("Numbered", false), Ev::Turn];
    evs.extend(tool("read", "a.txt", &["a"], 0, How::Done));
    evs.extend(tool("read", "b.txt", &["b"], 0, How::Done));
    evs.extend(tool("ran", "ls", &[], 0, How::Done));
    evs.extend(tool("ran", &long, &[], 0, How::Done));
    evs.extend(tool("ran", "echo hi", &["hi"], 0, How::Done));
    evs.extend(tool("read", "big.txt", &["big"], 10, How::Done));
    evs.extend(tool("read", "fail.txt", &["error"], 0, How::Failed));
    evs.extend(tool("ran", "true", &[], 0, How::Failed));
    evs.push(Ev::Text("done".into()));
    evs.extend(tool("edited", "x.rs", &["+line"], 0, How::Done));
    let events: Vec<Event> = evs
        .into_iter()
        .enumerate()
        .map(|(i, ev)| Event {
            at: i as Ms,
            who: "t".into(),
            ev,
        })
        .collect();
    let m = model_of(events, 1000);
    let agent = m.get("t").unwrap();
    assert_eq!(span(agent, 1), 2, "consecutive quiet reads are combined");
    let combined = row_text(&entry_rows(agent, 1, 100));
    assert!(
        combined.contains("a.txt") && combined.contains("b.txt"),
        "{combined}"
    );
    assert!(!combined.contains("/1"), "{combined}");

    let expected = [
        (0, None),
        (1, None),
        (2, None),
        (3, None),
        (4, Some(1)),
        (5, Some(2)),
        (6, Some(3)),
        (7, Some(4)),
        (8, None),
        (9, None),
        (10, Some(5)),
    ];
    let details = DetailIndex::of(agent);
    for (idx, no) in expected {
        assert_eq!(detail_no(agent, idx), no, "entry {idx}");
        assert_eq!(details.no(idx), no, "entry {idx}");
    }
    for (no, idx) in [(1, 4), (2, 5), (3, 6), (4, 7), (5, 10)] {
        assert_eq!(detail(agent, no), Some(idx), "output {no}");
        assert_eq!(details.find(no), Some(idx), "output {no}");
    }
    assert_eq!(detail(agent, 0), None);
    assert_eq!(detail(agent, 6), None);
    assert_eq!(last_detail(agent), Some(10));
    for (idx, no) in [(4, "1"), (5, "2"), (6, "3"), (7, "4"), (10, "5")] {
        let rows = row_text(&entry_rows(agent, idx, 100));
        assert!(rows.contains(&format!("/{no}")), "entry {idx}: {rows}");
    }
    let index = detail(agent, 5).unwrap();
    let page = detail_page(agent, index, 100);
    let text = page
        .iter()
        .map(|line| line.row.iter().map(|x| x.1.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        text.contains("edited") && text.contains("x.rs") && text.contains("+line"),
        "{text}"
    );
    let mut page = vec![Line {
        row: vec![(S::Plain, " · /2".into())],
        ..Line::default()
    }];
    link_references(&mut page, agent, &[0], &details);
    assert!(page[0].links.iter().any(
        |(_, target)| matches!(target, Target::Link(_, inner) if **inner == Target::Detail(5))
    ));
}

#[test]
fn reasoning_is_one_line_that_names_its_kind_and_opens_a_page() {
    let think = |kind, text: &str, live| Ev::Reasoning {
        kind,
        text: text.into(),
        live,
    };
    let opened = Ev::Open {
        title: "Is it so?".into(),
        role: "look".into(),
        route: "m".into(),
        reach: String::new(),
        blind: false,
        files: crate::event::Files::Read,
        lead: false,
        timed: true,
    };
    let mut events = vec![
        opened,
        Ev::Turn,
        think(ReasoningKind::Text, "Weighing **both** sides.", false),
        think(ReasoningKind::Summary, "Compared both.", false),
        think(ReasoningKind::Encrypted, "", false),
        Ev::Text("It is so.".into()),
        Ev::Turn,
        think(ReasoningKind::Encrypted, "", false),
        think(ReasoningKind::Encrypted, "", false),
        Ev::Text("Still so.".into()),
        think(ReasoningKind::Text, "Not done", true),
    ];
    let model = |events: &[Ev]| {
        let event = |ev: &Ev| Event {
            at: 1,
            who: "t".into(),
            ev: ev.clone(),
        };
        model_of(events.iter().map(event).collect(), 1000)
    };
    let m = model(&events);
    let agent = m.get("t").unwrap();
    let shown = row_text(&rows_between(agent, 0, agent.entries.len(), 80));
    assert!(
        shown.contains("reasoning · /1") && shown.contains("reasoning summary · /2"),
        "{shown}"
    );
    // The text itself is collapsed. Data that cannot be read is mentioned once in a turn, and only
    // if there is nothing else.
    assert!(
        !shown.contains("Weighing") && shown.matches("not readable").count() == 1,
        "{shown}"
    );
    let page = |agent: &Agent, no| all_of(&detail_page(agent, detail(agent, no).unwrap(), 80));
    assert!(page(agent, 1).contains("from the model") && page(agent, 1).contains("Weighing both"));
    assert!(page(agent, 2).contains("written by the provider"));
    assert!(page(agent, 3).contains("still being received") && page(agent, 3).contains("Not done"));
    // Ctrl-O still refers to commands.
    assert_eq!(last_detail(agent), None);

    // An interrupted response removes its reasoning while the page may be open.
    let gone = detail(agent, 3).unwrap();
    events.pop();
    let m = model(&events);
    let page = all_of(&detail_page(m.get("t").unwrap(), gone, 80));
    assert!(page.contains("no longer available"), "{page}");
}
