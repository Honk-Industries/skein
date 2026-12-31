use super::*;

fn page(number: u64, text: &str, address: &str) -> Record {
    Record::Page {
        id: format!("page-{number}"),
        number,
        way: vec![address.to_string()],
        read_at: 0,
        shared: false,
        sha256: String::new(),
        bytes: text.len() as u64,
        hidden: 0,
        dated: None,
        title: None,
        text: text.to_string(),
        links: Vec::new(),
    }
}

fn search(number: u64, by: &str) -> Record {
    Record::Search {
        id: format!("search-{number}"),
        number,
        by: by.to_string(),
        queries: Vec::new(),
        goal: None,
        asked_at: 0,
        shared: false,
        pages: 0,
        text: String::new(),
        links: Vec::new(),
    }
}

// DESIGN.md WEB-09
#[test]
fn waiting_for_a_shared_page_has_a_time_limit() {
    let thread = std::env::temp_dir().join(format!(
        "skein-web-lock-{}-{}",
        std::process::id(),
        crate::durability::random_hex().unwrap()
    ));
    fs::create_dir_all(&thread).unwrap();
    let cache = PageCache::open(&thread).unwrap();
    let first = cache
        .lock("page", Instant::now() + Duration::from_secs(5))
        .unwrap();
    let until = Instant::now() + Duration::from_millis(100);
    let (started, begun) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let _ = started.send(());
        cache.lock("page", until)
    });
    begun.recv().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    drop(first);
    let err = match waiter.join().unwrap() {
        Ok(_) => panic!("waiting for the page lock must time out"),
        Err(err) => err,
    };
    assert!(
        err.contains("wait timed out before lock was acquired"),
        "{err}"
    );
    let _ = fs::remove_dir_all(&thread);
}

// DESIGN.md WEB-07 WEB-08 SRCH-06
#[test]
fn sources_preserve_exact_classification_validation_and_deduplication() {
    let records = vec![
        page(7, "old\nlines\nextra", "https://old.example/"),
        search(2, "first"),
        page(2, "page two", "https://two.example/"),
        page(7, "one\ntwo", "https://new.example/"),
        // An empty later page does not hide the last nonempty page with this number.
        page(7, "", "https://empty.example/"),
        // The first search record with a number supplies its description.
        search(2, "second"),
        page(8, "eight", "https://eight.example/"),
    ];
    let answer = "7.txt s2.txt 2.txt 7.txt:0 7.txt:3 7.txt:2 7.txt s2.txt \
                  9.txt:4 s9.txt 8.txt as8.txt";
    let read = "1970-01-01 00:00 UTC";
    assert_eq!(
        sources(answer, &records),
        [
            format!("7.txt is https://new.example/, read {read}"),
            format!("s2.txt is what first showed of pages, asked {read}; no page that was opened"),
            format!("2.txt is https://two.example/, read {read}"),
            "7.txt:0: that page has no such line".to_string(),
            "7.txt:3: that page has no such line".to_string(),
            "9.txt: it opened no such page".to_string(),
            "s9.txt: it made no such search".to_string(),
            format!("8.txt is https://eight.example/, read {read}"),
        ]
    );
}
