//! `skein add` and `skein refresh` with a mock of OpenRouter's model list on this computer.

use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

struct Home {
    dir: PathBuf,
    /// The current content of the model list and the requests received, including headers.
    list: Arc<Mutex<Value>>,
    asked: Arc<Mutex<Vec<String>>>,
}

fn served(tag: &str, who: &str, input: &str) -> Value {
    json!({"tag": tag, "provider_name": who, "context_length": 1_048_576, "max_prompt_tokens": null,
        "pricing": {"prompt": input, "completion": "0.00000375", "input_cache_read": "0.0000000375", "discount": 0},
        "supported_parameters": ["tools", "reasoning"]})
}

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("skein-add-{}-{name}", std::process::id()));
        fs::create_dir_all(dir.join("work")).unwrap();
        let dir = dir.canonicalize().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let list = json!({"about": {"reasoning": {"supported_efforts": ["high", "low"]}},
            "endpoints": [served("acme/flex", "Acme", "0.00000075"), served("acme", "Acme", "0.0000015")]});
        let home = Self {
            dir,
            list: Arc::new(Mutex::new(list)),
            asked: Arc::default(),
        };
        let (list, asked) = (Arc::clone(&home.list), Arc::clone(&home.asked));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut s = stream.unwrap();
                let (mut head, mut byte) = (Vec::new(), [0u8; 1]);
                while !head.ends_with(b"\r\n\r\n") && s.read(&mut byte).unwrap() == 1 {
                    head.push(byte[0]);
                }
                let head = String::from_utf8(head).unwrap();
                let list = list.lock().unwrap();
                let one = |id: &str| {
                    json!({"id": id, "context_length": 9000, "supported_parameters": ["tools"],
                    "pricing": {"prompt": "0.000001", "completion": "0.000002"}})
                };
                let many = ["acme/swift-2.5", "acme/old", "other/swift"].map(one);
                let (code, body) = match head.split(' ').nth(1).unwrap() {
                    "/v1/model/acme/swift-2.5" => (200, json!({"data": list["about"]})),
                    "/v1/models/acme/swift-2.5/endpoints" => {
                        (200, json!({"data": {"endpoints": list["endpoints"]}}))
                    }
                    "/v1/models" => (200, json!({"data": many})),
                    _ => (404, json!({"error": {"code": 404}})),
                };
                asked.lock().unwrap().push(head);
                let body = body.to_string();
                let _ = write!(
                    s,
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        // The credential file is separate from the address that serves the model list.
        let key = home.dir.join(".config/skein/openrouter.key");
        home.write(
            "routes/own.json",
            &json!({"base_url": url, "model": "acme/old", "billing": "metered",
            "provider_only": ["acme", "other"], "credential_file": key})
            .to_string(),
        );
        home.write(
            "roles/look.json",
            "{\n  \"view\": {\"read\": [\".\"]},\n  \"routes\": [\"own\"], \"system_prompt\": \"Mine.\"\n}\n",
        );
        home.write("openrouter.key", "sk-planted-key");
        home
    }
    fn write(&self, file: &str, text: &str) {
        let f = self.dir.join(".config/skein").join(file);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.dir.join(".config/skein").join(file)).unwrap()
    }
    fn route(&self, name: &str) -> Value {
        serde_json::from_str(&self.read(&format!("routes/{name}.json"))).unwrap()
    }
    fn routes(&self) -> usize {
        fs::read_dir(self.dir.join(".config/skein/routes"))
            .unwrap()
            .count()
    }
    fn skein(&self, args: &[&str]) -> (i32, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_skein"));
        let o = c
            .args(args)
            .env("HOME", &self.dir)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(self.dir.join("work"));
        let o = o.output().unwrap();
        let said = [o.stdout, o.stderr].concat();
        (o.status.code().unwrap(), String::from_utf8(said).unwrap())
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn add_requires_a_provider_and_changes_no_role() {
    let home = Home::new("add");
    let role = home.read("roles/look.json");
    // Without a provider, `skein add` lists the available providers and selects none.
    let (code, said) = home.skein(&["add", "acme/swift-2.5"]);
    assert!(
        code == 0 && said.contains("acme/flex  $0.75 in, $0.0375 cached, $3.75 out"),
        "{said}"
    );
    assert!(
        said.ends_with("Specify a provider, such as its maker: skein add acme/swift-2.5@acme\n"),
        "{said}"
    );
    assert!(
        said.contains("Prices are per million tokens. The context size is 1048k tokens"),
        "{said}"
    );
    assert!(
        said.contains("efforts: low, high")
            && said.contains("Nothing was added")
            && home.routes() == 1,
        "{said}"
    );
    for (wrong, why) in [
        ("acme/swift-2.5@nobody", "is not a provider of"),
        (
            "acme/swift-2.5@acme:max",
            "supports the efforts low, high, not \"max\"",
        ),
        ("acme/none@acme", "doesn't offer a model"),
        ("acme/../x@acme", "is not a valid OpenRouter model name"),
        (
            "swift",
            "is neither a route nor a known model of a subscription",
        ),
    ] {
        let (code, said) = home.skein(&["add", wrong]);
        assert!(
            code == 2 && said.contains(why) && home.routes() == 1,
            "{wrong}: {said}"
        );
    }

    let (code, said) = home.skein(&["add", "acme/swift-2.5@acme/flex:high"]);
    assert!(
        code == 0
            && said.contains("No role allows it yet")
            && said.contains("created route \"swift-2-5\" -- use -n to choose a shorter name"),
        "{said}"
    );
    let r = home.route("swift-2-5");
    assert_eq!(
        (&r["provider_only"], &r["expected_response_provider"]),
        (&json!(["acme/flex"]), &json!("Acme"))
    );
    assert_eq!(
        (&r["reasoning_effort"], &r["efforts"]),
        (&json!("high"), &json!(["low", "high"]))
    );
    assert_eq!(
        (&r["price"]["input_usd"], &r["context_tokens"]),
        (&json!("0.75"), &json!(1_048_576))
    );
    assert_eq!(r["request"]["provider"]["data_collection"], "deny");
    assert_eq!(home.read("roles/look.json"), role);
    assert!(
        home.skein(&["ask", "-m", "swift-2-5", "hi"])
            .1
            .contains("swift-2-5"),
        "adding a route the role may use must be refused"
    );

    // Only `-r` changes a role, and it appends the route at the end of the list. The rest of the
    // file is unchanged.
    let (code, said) = home.skein(&["add", "-r", "look", "swift-2-5"]);
    assert!(
        code == 0 && said.contains("look can now use it") && !said.contains("created route"),
        "{said}"
    );
    let now = home.read("roles/look.json");
    assert!(
        now.starts_with("{\n  \"view\": {\"read\": [\".\"]},\n")
            && now.ends_with(", \"system_prompt\": \"Mine.\"\n}\n")
    );
    assert_eq!(
        serde_json::from_str::<Value>(&now).unwrap()["routes"],
        json!(["own", "swift-2-5"])
    );
    home.skein(&["add", "-r", "look", "acme/swift-2.5@acme/flex:high"]);
    assert_eq!(
        (home.read("roles/look.json"), home.routes()),
        (now.clone(), 2),
        "adding it again must change nothing"
    );

    // A role that inherits from another keeps the inherited routes, and Skein writes no invalid
    // setting.
    home.write(
        "roles/patient.json",
        "{\n  \"like\": \"look\", \"subagents\": [\"own\"]\n}\n",
    );
    home.write("roles/look.json", &role);
    let (code, said) = home.skein(&["add", "-r", "patient", "swift-2-5"]);
    assert!(code == 0, "{said}");
    let patient: Value = serde_json::from_str(&home.read("roles/patient.json")).unwrap();
    assert_eq!(patient["routes"], json!(["own", "swift-2-5"]));
    home.write("roles/look.json", &now);

    // A different provider for the same model gets a separate route and never replaces an existing
    // one.
    let (code, said) = home.skein(&["add", "acme/swift-2.5@acme"]);
    assert!(
        code == 2 && said.contains("acme/flex") && said.contains("-n"),
        "{said}"
    );
    assert_eq!(
        home.skein(&["add", "-n", "swift-now", "acme/swift-2.5@acme"])
            .0,
        0
    );
    assert_eq!(
        (
            home.route("swift-2-5"),
            &home.route("swift-now")["provider_only"]
        ),
        (r, &json!(["acme"]))
    );
    // The first route of the role is invalid: Skein sends no request to the remaining routes and
    // names the offending file in the error.
    home.write("routes/own.json", "{}");
    let (code, said) = home.skein(&["ask", "hi"]);
    assert!(
        code == 2 && said.contains("routes/own.json") && said.ends_with("; try: skein model\n"),
        "{said}"
    );
    assert!(!home
        .skein(&["ask", "-m", "own", "hi"])
        .1
        .contains("try: skein model"));
    // The model list is public, so Skein requests it without the key.
    let asked = home.asked.lock().unwrap();
    assert!(
        !asked.is_empty()
            && asked
                .iter()
                .all(|a| a.starts_with("GET ") && !a.contains("planted")),
        "{asked:?}"
    );
}

#[test]
fn refresh_updates_facts_and_keeps_user_settings() {
    let home = Home::new("refresh");
    assert_eq!(
        home.skein(&["add", "-n", "x", "acme/swift-2.5@acme/flex:high"])
            .0,
        0
    );
    // A refresh keeps custom settings and their formatting.
    let original = home.read("routes/x.json").replace(
        "\"stream\": true",
        "\"prompt_cache\":true,   \"stream\": true",
    );
    home.write("routes/x.json", &original);
    let (code, said) = home.skein(&["refresh", "x"]);
    assert!(
        code == 0 && said == "x: price unchanged\n" && home.read("routes/x.json") == original,
        "{said}"
    );

    let mut price_change = served("acme/flex", "Acme", "0.000002");
    price_change["max_prompt_tokens"] = json!(500_000);
    let other = served("acme", "Acme", "0.000001");
    home.list.lock().unwrap()["endpoints"] = json!([price_change, other]);
    let (code, said) = home.skein(&["refresh", "x"]);
    assert!(
        code == 0 && said.contains("$2.00 in") && said.contains("instead of $0.75 in"),
        "{said}"
    );
    assert!(
        said.contains("takes 500000 tokens instead of 1048576"),
        "{said}"
    );
    let now = home.read("routes/x.json");
    assert_eq!(
        now,
        original
            .replace("\"0.75\"", "\"2.00\"")
            .replace("1048576", "500000"),
        "only the price and context size may change"
    );

    // Prices that do not fit into the four numeric fields are listed separately. Repeating
    // decimals must not corrupt the file.
    {
        let mut list = home.list.lock().unwrap();
        let price = &mut list["endpoints"][0]["pricing"];
        price["input_cache_write"] = json!("0.0000000416666666666667");
        price["request"] = json!("0.005");
        price["overrides"] = json!([{"min_prompt_tokens": 272_000, "prompt": "0.000004", "completion": "0.000015"},
            {"utc_start": 1500, "utc_end": 100, "prompt": "0.000001"}]);
    }
    let (code, said) = home.skein(&["refresh", "x"]);
    let more = "$0.005 per request; $4.00 in, $15.00 out above 272000 tokens; $1.00 in from 15:00 to 01:00 UTC";
    assert!(
        code == 0 && said.contains("$0.041667 cache write") && said.contains(more),
        "{said}"
    );
    let price = home.route("x")["price"].clone();
    assert_eq!(price["request_usd"], "0.005");
    assert_eq!(
        price["conditional"],
        json!([{"above_tokens": 272_000, "input_usd": "4.00", "output_usd": "15.00"},
            {"hours": [["15:00", "01:00"]], "input_usd": "1.00"}])
    );
    assert!(price["also"].is_null(), "{price}");
    home.write("roles/look.json", &json!({"routes": ["x"]}).to_string());
    assert!(home.skein(&["model"]).1.contains(more));

    // Older versions stored these charges in a single text note. Refresh converts the file and
    // reports no price change.
    let mut old = home.route("x");
    let fields = old["price"].as_object_mut().unwrap();
    fields.remove("request_usd");
    fields.remove("conditional");
    fields.insert(
        "also".into(),
        json!("$0.005 for each request; above 272000 tokens: $4.00 in, $15.00 out; from 15:00 to 01:00 UTC: $1.00 in"),
    );
    home.write("routes/x.json", &old.to_string());
    assert_eq!(
        home.skein(&["refresh", "x"]),
        (0, "x: price unchanged\n".into())
    );
    assert_eq!(home.route("x")["price"], price);
    // The provider's list can state more decimal places than a field can have.
    home.list.lock().unwrap()["endpoints"][0]["pricing"]["request"] = json!("0.0166666666666667");
    assert_eq!(home.skein(&["refresh", "x"]).0, 0);
    let long = home.route("x")["price"].clone();
    assert_eq!(long["request_usd"], "0.016666666667");
    let note = old["price"]["also"]
        .as_str()
        .unwrap()
        .replace("$0.005", "$0.0166666666666667");
    old["price"]["also"] = json!(note);
    home.write("routes/x.json", &old.to_string());
    assert_eq!(
        home.skein(&["refresh", "x"]),
        (0, "x: price unchanged\n".into())
    );
    assert_eq!(
        home.route("x")["price"],
        long,
        "the fee must not be stored twice"
    );
    home.list.lock().unwrap()["endpoints"][0]["pricing"]["request"] = json!("0.005");
    // A note written by the user is kept and excluded from the comparison.
    old["price"] = price.clone();
    old["price"]["also"] = json!("cheaper for students");
    home.write("routes/x.json", &old.to_string());
    assert_eq!(
        home.skein(&["refresh", "x"]),
        (0, "x: price unchanged\n".into())
    );
    assert_eq!(home.route("x")["price"]["also"], "cheaper for students");
    home.write("routes/x.json", &now);
    // The list covers every hour of the week. Hours charged at the standard price must not appear
    // in the summary.
    {
        let work = json!(["monday", "tuesday", "wednesday", "thursday", "friday"]);
        let at = |from: u64, to: u64, usd: &str| json!({"utc_start": from, "utc_end": to, "utc_days": work, "prompt": usd});
        let (same, twice) = ("0.000002", "0.000004");
        let mut list = home.list.lock().unwrap();
        let price = &mut list["endpoints"][0]["pricing"];
        price["request"] = json!("0");
        price["overrides"] = json!([{"utc_days": ["saturday", "sunday"], "prompt": same}, at(0, 100, same),
            at(100, 400, twice), at(400, 600, same), at(600, 1000, twice), at(1000, 0, same)]);
    }
    let (_, said) = home.skein(&["refresh", "x"]);
    let more = "$4.00 in from 01:00 to 04:00 and 06:00 to 10:00 UTC, on Monday to Friday";
    assert!(said.contains(more), "{said}");
    let hours = &home.route("x")["price"]["conditional"];
    assert_eq!(hours.as_array().map(Vec::len), Some(1), "{hours}");
    assert_eq!(
        hours[0]["hours"],
        json!([["01:00", "04:00"], ["06:00", "10:00"]])
    );
    // The priority tier has its own price, which the model list does not contain.
    let mine = home.read("routes/x.json");
    home.write(
        "routes/x.json",
        &mine.replacen('{', "{\"service_tier\": \"priority\",", 1),
    );
    let (code, said) = home.skein(&["refresh", "x"]);
    assert!(
        code == 1 && said.contains("a price for tier priority; nothing was changed"),
        "{said}"
    );
    let (code, said) = home.skein(&["add", "-r", "look", "acme/swift-2.5@acme/flex:high"]);
    assert!(
        code == 0 && said.contains("-m swift-2-5") && !said.contains("tier"),
        "a different provider must be a different route: {said}"
    );
    fs::remove_file(home.dir.join(".config/skein/routes/swift-2-5.json")).unwrap();
    home.write("routes/x.json", &mine);
    home.write(
        "routes/torn.json",
        "\u{feff}{\"base_url\": \"https://openrouter.ai/api/v1/\"}",
    );
    assert!(
        home.skein(&["refresh"]).1.contains("torn: "),
        "an unreadable route must be named"
    );
    fs::remove_file(home.dir.join(".config/skein/routes/torn.json")).unwrap();
    let now = mine;

    // When the selected provider is no longer available, Skein reports this and does not replace
    // the provider.
    home.list.lock().unwrap()["about"]["reasoning"]["supported_efforts"] = json!(["low"]);
    let (code, said) = home.skein(&["refresh", "x"]);
    assert!(
        code == 1 && said.contains("no longer supports effort high; nothing was changed"),
        "{said}"
    );
    home.list.lock().unwrap()["endpoints"] = json!([served("acme", "Acme", "0.000001")]);
    let (code, said) = home.skein(&["refresh"]);
    assert!(
        code == 1
            && said.contains("x: acme/flex no longer offers acme/swift-2.5; nothing was changed"),
        "{said}"
    );
    assert!(said.contains("own: it allows several providers"), "{said}");
    assert_eq!(home.read("routes/x.json"), now);
    assert_eq!(home.skein(&["refresh", "none"]).0, 2);
}

#[test]
fn new_subscription_model_reuses_the_existing_route_settings() {
    let home = Home::new("plan");
    let original = json!({"base_url": "https://api.openai.com/v1", "model": "gpt-6-luna", "billing": "subscription",
        "stream": true, "credential_file": "/keys/other.json", "credits_blocked_on": "2026-12-24", "reasoning_effort": "low"});
    home.write("routes/small.json", &original.to_string());
    let (code, said) = home.skein(&["add", "sol:high"]);
    assert!(
        code == 0 && said.contains("gpt-6.2-sol · on your ChatGPT subscription · effort high"),
        "{said}"
    );
    let sol = home.route("sol");
    for same in [
        "base_url",
        "billing",
        "credential_file",
        "credits_blocked_on",
        "stream",
    ] {
        assert_eq!(sol[same], original[same], "{same}");
    }
    assert_eq!(
        (&sol["reasoning_effort"], &sol["context_tokens"]),
        (&json!("high"), &json!(500_000))
    );
    // The existing route is found by its model, regardless of its name.
    let (code, said) = home.skein(&["add", "-r", "look", "luna"]);
    assert!(
        code == 0 && said.contains("-m small") && home.routes() == 3,
        "{said}"
    );
    assert!(home.skein(&["config"]).1.contains(
        "also included in your ChatGPT subscription: astra, terra; to add one: skein add astra"
    ));
    assert!(
        home.asked.lock().unwrap().is_empty(),
        "no request may be sent"
    );
    // A new sign-in gets separate routes that do not reuse the credits confirmation recorded for a
    // different account.
    for name in ["sol", "small"] {
        fs::remove_file(home.dir.join(format!(".config/skein/routes/{name}.json"))).unwrap();
    }
    home.write("routes/other.json", &original.to_string());
    home.write("chatgpt.json", "{}");
    home.skein(&["config"]);
    let sol = home.route("sol");
    assert!(
        sol["credential_file"]
            .as_str()
            .unwrap()
            .ends_with("/.config/skein/chatgpt.json"),
        "{sol}"
    );
    assert!(
        sol["credits_blocked_on"]
            .as_str()
            .unwrap()
            .contains("the date you confirmed"),
        "{sol}"
    );
}

#[test]
fn model_search_matches_substrings_and_writes_nothing() {
    let home = Home::new("like");
    let (code, said) = home.skein(&["add", "-l", "SWIFT"]);
    assert!(
        code == 0 && said.contains("acme/swift-2.5") && said.contains("other/swift"),
        "{said}"
    );
    assert!(
        !said.contains("acme/old") && said.contains("$1.00 in, $2.00 out"),
        "{said}"
    );
    let (code, said) = home.skein(&["add", "-l", "nothing-like-it"]);
    assert!(
        code == 1 && said.contains("No model at OpenRouter matches"),
        "{said}"
    );
    let (code, said) = home.skein(&["add", "-j", "acme/swift-2.5"]);
    let page: Value = serde_json::from_str(&said).unwrap();
    assert!(
        code == 0 && page["providers"].as_array().unwrap().len() == 2,
        "{said}"
    );
    assert_eq!(home.routes(), 1);
    // Neither the key nor the search text is sent.
    let asked = home.asked.lock().unwrap().join("\n").to_lowercase();
    assert!(
        !asked.contains("authorization")
            && !asked.contains("sk-planted")
            && !asked.contains("nothing-like"),
        "{asked}"
    );
}

#[test]
fn only_known_service_tiers_are_accepted() {
    let home = Home::new("tier");
    let (code, said) = home.skein(&["add", "-t", "priority", "-n", "fast", "acme/swift-2.5@acme"]);
    assert!(code == 0, "{said}");
    assert_eq!(home.route("fast")["service_tier"], "priority");
    // The model list does not contain a price for this tier, and Skein invents none.
    assert!(
        home.route("fast").get("price").is_none(),
        "{}",
        home.route("fast")
    );
    let (code, said) = home.skein(&["add", "-t", "sooner", "acme/swift-2.5@acme"]);
    assert!(
        code == 2
            && said.contains("the tier must be default, flex or priority")
            && home.routes() == 2,
        "{said}"
    );
}
