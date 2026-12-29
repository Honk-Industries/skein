(import (chezscheme))
(include "util.scm")
(include "ipc.scm")
(include "money.scm")
(include "accounting.scm")
(include "journal.scm")
(include "context.scm")
(include "events.scm")
(include "request.scm")

(define tests-run 0)
(define tests-failed 0)

(define (check name got expected)
  (set! tests-run (+ tests-run 1))
  (if (equal? got expected)
      #t
      (begin
        (set! tests-failed (+ tests-failed 1))
        (display "FAIL ") (display name) (newline)
        (display "  expected: ") (write expected) (newline)
        (display "  got:      ") (write got) (newline))))

(define (check-true name v) (check name (if v #t #f) #t))
(define (check-false name v) (check name (if v #t #f) #f))
(define (check-contains name s sub)
  (set! tests-run (+ tests-run 1))
  (if (and (string? s) (str-find s sub 0))
      #t
      (begin
        (set! tests-failed (+ tests-failed 1))
        (display "FAIL ") (display name) (newline)
        (display "  expected substring: ") (write sub) (newline)
        (display "  got: ") (write s) (newline))))

(define (jv s)
  (let ((r (json-parse s)))
    (if (eq? (car r) 'ok)
        (cdr r)
        (error 'jv "bad JSON in test" s (cdr r)))))

(define (jrec s) (jv s))

(define (ok-thread records)
  (let ((r (replay-records records
                           (map (lambda (i) (+ 1000 i)) (my-iota (length records)))
                           (map (lambda (i) (string-append "sha" (number->string i)))
                                (my-iota (length records))))))
    (if (eq? (car r) 'ok) (cdr r) (error 'ok-thread "replay failed" (cdr r)))))

(define (err-thread records)
  (let ((r (replay-records records
                           (map (lambda (i) (+ 1000 i)) (my-iota (length records)))
                           (map (lambda (i) (string-append "sha" (number->string i)))
                                (my-iota (length records))))))
    (if (eq? (car r) 'err) (cdr r) #f)))

(define (my-iota n)
  (let loop ((i 0) (acc '()))
    (if (= i n) (reverse acc) (loop (+ i 1) (cons i acc)))))

;;; --- IPC values and streams ----------------------------------------------

(check "ipc null" (ipc-parse-value-token "n") (cons 'ok 'null))
(check "ipc true" (ipc-parse-value-token "t") (cons 'ok 'true))
(check "ipc false" (ipc-parse-value-token "f") (cons 'ok 'false))
(check "ipc number" (ipc-parse-value-token "d3:1.5") (cons 'ok (jnum "1.5")))
(check "ipc number negative exponent"
       (ipc-parse-value-token "d5:1e-10") (cons 'ok (jnum "1e-10")))
(check "ipc number invalid" (car (ipc-parse-value-token "d2:+1")) 'err)
(check "ipc number overflow grammar" (car (ipc-parse-value-token "d3:1e")) 'err)
(check "ipc string ascii"
       (cdr (ipc-parse-value-token "s2:6869")) "hi")
(check "ipc string NUL"
       (cdr (ipc-parse-value-token "s3:610062")) (string-append "a" (string #\nul) "b"))
(check "ipc string unicode"
       (cdr (ipc-parse-value-token "s2:c3a9")) "é")
(check "ipc string uppercase hex rejected"
       (car (ipc-parse-value-token "s1:4A")) 'err)
(check "ipc string odd hex rejected"
       (car (ipc-parse-value-token "s1:4")) 'err)
(check "ipc string short rejected"
       (car (ipc-parse-value-token "s3:6162")) 'err)
(check "ipc string missing colon"
       (car (ipc-parse-value-token "s2")) 'err)
(check "ipc string invalid utf8"
       (car (ipc-parse-value-token "s1:ff")) 'err)
(check "ipc array"
       (cdr (ipc-parse-value-token "afne"))
       (jarr (list 'false 'null)))
(check "ipc array unterminated"
       (car (ipc-parse-value-token "af")) 'err)
(check "ipc object duplicate key last wins"
       (jget (cdr (ipc-parse-value-token "os1:61d1:1s1:61d1:2e")) "a")
       (jnum "2"))
(check "ipc object non-string key rejected"
       (car (ipc-parse-value-token "od1:1ne")) 'err)
(check "ipc value trailing bytes"
       (car (ipc-parse-value-token "nn")) 'err)
(check "ipc value roundtrip"
       (ipc-parse-value-token
        (ipc-write-value (jv "{\"a\":[1,true,null,\"é\\u0000\"],\"a\":2}")))
       (cons 'ok (jv "{\"a\":[1,true,null,\"é\\u0000\"],\"a\":2}")))

(define (sha n) (make-string 64 (string-ref "0123456789abcdef" n)))
(define ok-ipc
  (string-append "SKIPC1\n"
                 "F 1 - " (sha 0) " "
                 (ipc-write-value (jobj (list (cons "k" 'null)))) "\n"
                 "T clean 10\nZ\n"))
(let ((r (ipc-parse ok-ipc)))
  (check "ipc stream ok" (car r) 'ok)
  (check "ipc stream frame count" (length (ipc-stream-frames (cdr r))) 1)
  (check "ipc stream tail" (ipc-tail-state (ipc-stream-tail (cdr r))) 'clean))
(check "ipc missing magic" (car (ipc-parse "")) 'err)
(check "ipc bad magic" (car (ipc-parse "NOPE\nZ\n")) 'err)
(check "ipc unterminated" (car (ipc-parse "SKIPC1\nZ")) 'err)
(check "ipc empty line" (car (ipc-parse "SKIPC1\n\nT clean 0\nZ\n")) 'err)
(check "ipc missing end" (car (ipc-parse "SKIPC1\nT clean 0\n")) 'err)
(check "ipc Z without tail" (car (ipc-parse "SKIPC1\nZ\n")) 'err)
(check "ipc message after Z"
       (car (ipc-parse (string-append "SKIPC1\nT clean 0\nZ\nF 1 - " (sha 0) " n\n")))
       'err)
(check "ipc frame after tail"
       (car (ipc-parse (string-append "SKIPC1\nT clean 0\nF 1 - " (sha 0) " n\nZ\n")))
       'err)
(check "ipc second tail" (car (ipc-parse "SKIPC1\nT clean 0\nT clean 0\nZ\n")) 'err)
(check "ipc bad frame seq"
       (car (ipc-parse (string-append "SKIPC1\nF x - " (sha 0) " n\nT clean 0\nZ\n")))
       'err)
(check "ipc bad sha"
       (car (ipc-parse "SKIPC1\nF 1 - bad n\nT clean 0\nZ\n")) 'err)
(check "ipc X failure"
       (let ((r (ipc-parse "SKIPC1\nX 6869\n")))
         (list (car r) (ipc-stream-failure (cdr r))))
       (list 'ok "hi"))
(check "ipc after X rejected"
       (car (ipc-parse "SKIPC1\nX 6869\nZ\n")) 'err)
(check "ipc tail detail"
       (let ((r (ipc-parse "SKIPC1\nT torn 42 6f6f7073\nZ\n")))
         (let ((t (ipc-stream-tail (cdr r))))
           (list (ipc-tail-state t) (ipc-tail-offset t) (ipc-tail-detail t))))
       (list 'torn 42 "oops"))

;;; --- JSON text codec -----------------------------------------------------

(check "json canonical sorting"
       (json-write-canonical (jv "{\"b\":1,\"a\":2,\"c\":[true,null]}"))
       "{\"a\":2,\"b\":1,\"c\":[true,null]}")
(check "json escaping"
       (json-write-canonical (jv "\"a\\\"b\\\\c\\n\\t\\u0001é\""))
       "\"a\\\"b\\\\c\\n\\t\\u0001é\"")
(check "json surrogate pair"
       (cdr (json-parse "\"\\ud83d\\ude00\""))
       "😀")
(check "json lone high surrogate rejected"
       (car (json-parse "\"\\ud800\"")) 'err)
(check "json lone low surrogate rejected"
       (car (json-parse "\"\\udc00\"")) 'err)
(check "json raw control rejected"
       (car (json-parse "\"a\nb\"")) 'err)
(check "json trailing rejected"
       (car (json-parse "1 2")) 'err)
(check "json duplicate last wins lookup"
       (jget (jv "{\"a\":1,\"a\":2}") "a") (jnum "2"))

;;; --- money ---------------------------------------------------------------

(check "pico parse decimal"
       (parse-decimal-str "0.000007725" #f) (cons 'ok 7725000))
(check "pico parse exponent"
       (parse-decimal-str "7.725e-6" #f) (cons 'ok 7725000))
(check "pico parse plus"
       (parse-decimal-str " +1.50 " #f) (cons 'ok 1500000000000))
(check "pico parse zero exponent"
       (parse-decimal-str "0e18" #f) (cons 'ok 0))
(check "pico parse precision rejected"
       (car (parse-decimal-str "1.2345678901234" #f)) 'err)
(check "pico parse ceil"
       (parse-decimal-str "1.2345678901234" #t) (cons 'ok 1234567890124))
(check "pico parse ceil subpico"
       (parse-decimal-str "1e-13" #t) (cons 'ok 1))
(check "pico parse negative rejected"
       (car (parse-decimal-str "-1" #f)) 'err)
(check "pico parse nan rejected"
       (car (parse-decimal-str "NaN" #f)) 'err)
(check "pico parse empty rejected"
       (car (parse-decimal-str "  " #f)) 'err)
(check "pico parse malformed rejected"
       (car (parse-decimal-str "1..2" #f)) 'err)
(check "pico parse exponent range"
       (car (parse-decimal-str "1e19" #f)) 'err)
(check "pico parse max i128"
       (parse-decimal-str "170141183460469231731687303.715884105727" #f)
       (cons 'ok i128-max))
(check "pico parse overflow"
       (car (parse-decimal-str "170141183460469231731687303.715884105728" #f))
       'err)
(check "pico format 1"
       (pico-to-decimal-string 1) "0.000000000001")
(check "pico format 0.1"
       (pico-to-decimal-string 100000000000) "0.10")
(check "pico format 0.0001"
       (pico-to-decimal-string 100000000) "0.0001")
(check "pico format 0"
       (pico-display 0) "$0.00")
(check "pico from picos negative"
       (car (pico-from-picos -1)) 'err)
(check "pico from picos max"
       (pico-from-picos i128-max) (cons 'ok i128-max))
(check "pico checked add overflow"
       (car (pico-checked-add i128-max 1)) 'err)
(check "pico json u64 boundary"
       (pico-to-json u64-max) (jnum "18446744073709551615"))
(check "pico json above u64 is string"
       (pico-to-json (+ u64-max 1)) (jstr "18446744073709551616"))
(check "pico from json number"
       (pico-from-json (jnum "100")) (cons 'ok 100))
(check "pico from json negative number"
       (car (pico-from-json (jnum "-1"))) 'err)
(check "pico from json too large number"
       (car (pico-from-json (jnum "18446744073709551616"))) 'err)
(check "pico from json string max"
       (pico-from-json (jstr " 170141183460469231731687303715884105727 "))
       (cons 'ok i128-max))
(check "pico from json string decimal rejected"
       (car (pico-from-json (jstr "1.5"))) 'err)
(check "pico from json value decimal"
       (pico-from-json-value (jstr "0.50") #f) (cons 'ok 500000000000))

(check "billing settled"
       (bo-parse (jv "{\"status\":\"settled\",\"cost_picos\":100}"))
       (cons 'ok (bo-settled 100)))
(check "billing zero"
       (bo-parse (jv "{\"status\":\"verified_zero\",\"reason\":\"local\"}"))
       (cons 'ok (bo-verified-zero "local")))
(check "billing not metered"
       (bo-parse (jv "{\"status\":\"not_metered\"}"))
       (cons 'ok (bo-not-metered)))
(check "billing unknown with reported"
       (bo-parse (jv "{\"status\":\"unknown\",\"reason\":\"x\",\"reported_cost_picos\":5}"))
       (cons 'ok (bo-unknown "x" 5)))
(check "billing reported zero"
       (bo-reported (bo-verified-zero "x")) 0)
(check "billing reported not metered"
       (bo-reported (bo-not-metered)) #f)
(check "billing reported unknown none"
       (bo-reported (bo-unknown "x" #f)) #f)

(define (mk-call billing on-plan)
  (make-call "2026-12-29" "mock" "this computer" billing on-plan #f 'true #f))

(let* ((s0 (sum-default))
       (r1 (sum-add s0 (mk-call (bo-settled 100) #f)))
       (r2 (sum-add (cdr r1) (mk-call (bo-verified-zero "local") #f)))
       (r3 (sum-add (cdr r2) (mk-call (bo-not-metered) #f)))
       (r4 (sum-add (cdr r3) (mk-call (bo-unknown "x" #f) #f)))
       (r5 (sum-add (cdr r4) (mk-call #f #t)))
       (r6 (sum-add (cdr r5) (mk-call #f #f)))
       (s (cdr r6)))
  (check "sum settled" (sum-settled s) 100)
  (check "sum unknown" (sum-unknown s) 2)
  (check "sum plan" (sum-plan s) 2)
  (check "sum fields"
         (json-write-canonical (sum-fields-json s))
         "{\"plan\":2,\"settled\":\"$0.0000000001\",\"unknown\":2}")
  (check "sum cells" (sum-cells s) '("$0.0000000001" "2" "2")))

(check "stop amounts default"
       (stop-amounts "1.00" "5.00")
       (cons 'ok (cons 1000000000000 5000000000000)))
(check "stop amounts invalid"
       (car (stop-amounts "2.00" "1.00")) 'err)
(check "stop amounts zero"
       (car (stop-amounts "0" "0")) 'err)

;;; --- journal replay and validation --------------------------------------

(define open-rec
  (jrec "{\"at\":1000,\"kind\":\"open\",\"thread\":\"11111111111111111111111111111111\",\"renderer\":1,\"unix_ms\":1000,\"role\":\"look\",\"version\":\"0.3.1\"}"))
(define terms-rec
  (jrec "{\"at\":1001,\"kind\":\"terms\",\"folder\":\"/tmp\",\"system\":\"Be brief.\",\"reads\":[],\"writes\":[],\"route\":{\"name\":\"mock\",\"base_url\":\"http://127.0.0.1:9/v1\",\"model\":\"mock\",\"billing\":\"metered\",\"settings\":{}}}"))
(define terms-rec2
  (jrec "{\"at\":1002,\"kind\":\"terms\",\"folder\":\"/tmp\",\"system\":\"Be brief.\",\"reads\":[],\"writes\":[\"/tmp\"],\"route\":{\"name\":\"mock\",\"base_url\":\"http://127.0.0.1:9/v1\",\"model\":\"mock\",\"billing\":\"metered\",\"settings\":{}}}"))
(define say-rec
  (jrec "{\"at\":1002,\"kind\":\"say\",\"text\":\"hi\",\"by\":\"owner\",\"after\":0}"))
(define model-intent-rec
  (jrec "{\"at\":1003,\"kind\":\"intent\",\"id\":\"m1\",\"effect\":{\"effect\":\"model\",\"api\":\"chat\",\"base_url\":\"http://127.0.0.1:9/v1\",\"billing\":\"metered\",\"system\":\"Be brief.\",\"params\":{\"model\":\"mock\",\"prompt_version\":2,\"stream\":false},\"request_sha256\":\"x\",\"reserved\":0}}"))
(define (model-intent-id id)
  (jv (string-append "{\"at\":1003,\"kind\":\"intent\",\"id\":\"" id "\",\"effect\":{\"effect\":\"model\",\"api\":\"chat\",\"base_url\":\"http://127.0.0.1:9/v1\",\"billing\":\"metered\",\"system\":\"Be brief.\",\"params\":{\"model\":\"mock\",\"prompt_version\":2,\"stream\":false},\"request_sha256\":\"x\",\"reserved\":0}}")))
(define (model-receipt id status billing text)
  (jv (string-append
       "{\"at\":1004,\"kind\":\"receipt\",\"id\":\"" id "\",\"duration_ms\":5,\"outcome\":{\"outcome\":\"model\",\"status\":\"" status
       "\",\"http_status\":200,\"response_provider\":null,\"response_model\":\"mock\",\"response_id\":null,\"prompt_tokens\":10,\"cached_tokens\":2,\"completion_tokens\":3,\"reasoning_tokens\":null,\"billing\":"
       billing ",\"text\":\"" text "\",\"tool_calls\":[],\"raw\":\"\",\"error\":null}}")))
(define settled-billing "{\"status\":\"settled\",\"cost_picos\":100000000}")
(define unknown-billing "{\"status\":\"unknown\",\"reason\":\"missing_usage_object\"}")
(define plan-billing "{\"status\":\"not_metered\"}")
(define zero-billing "{\"status\":\"verified_zero\",\"reason\":\"not_sent\"}")

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec
                           (model-receipt "m1" "completed" settled-billing "one"))))
       (ctx (context-of-thread th)))
  (check "replay thread id" (thread-id th) "11111111111111111111111111111111")
  (check "replay role" (thread-role th) "look")
  (check "replay next wait" (thread-next th) '(wait))
  (check "replay open effects" (thread-open-effects th) '())
  (check "replay last call unanswered" (thread-last-call-unanswered th) #f)
  (check "replay turn starts" (thread-turn-starts th) '(2))
  (check "replay context measured" (context-measured ctx) 13)
  (check "replay context estimated" (context-estimated ctx) 0))

(let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec))))
  (check "missing receipt open effects" (thread-open-effects th) '("m1"))
  (check "missing receipt unanswered" (thread-last-call-unanswered th) #t)
  (check "missing receipt next call model" (thread-next th) '(call-model)))

(check "duplicate intent rejected"
       (err-thread (list open-rec terms-rec model-intent-rec model-intent-rec))
       "duplicate effect id rejected: m1")
(check "orphan receipt rejected"
       (err-thread (list open-rec terms-rec (model-receipt "o1" "completed" settled-billing "x")))
       "receipt without a matching open intent: o1")
(check "second open rejected"
       (err-thread (list open-rec open-rec)) "second open record")
(check "malformed thread id rejected"
       (err-thread (list (jrec "{\"kind\":\"open\",\"thread\":\"bad\",\"renderer\":1,\"unix_ms\":1}")))
       "malformed thread id")
(check "unsupported renderer rejected"
       (err-thread (list (jrec "{\"kind\":\"open\",\"thread\":\"11111111111111111111111111111111\",\"renderer\":2,\"unix_ms\":1}")))
       "unsupported renderer version 2")
(check "journal must start with open"
       (err-thread (list say-rec)) "journal does not start with open")
(check "wrong outcome rejected"
       (err-thread (list open-rec model-intent-rec
                         (jrec "{\"kind\":\"receipt\",\"id\":\"m1\",\"duration_ms\":1,\"outcome\":{\"outcome\":\"tool\",\"ran\":true,\"error\":null,\"content\":\"{}\"}}")))
       "receipt without a matching open intent: m1")
(check "unknown record field rejected"
       (car (record-parse (jv "{\"kind\":\"say\",\"text\":\"x\",\"bogus\":1}"))) 'err)
(check "not_sent clears unanswered"
       (let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec
                                 (model-receipt "m1" "not_sent" zero-billing "")))))
         (thread-last-call-unanswered th))
       #f)
(check "failed receipt is unanswered"
       (let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec
                                 (model-receipt "m1" "failed" unknown-billing "")))))
         (thread-last-call-unanswered th))
       #t)

(define (tool-intent id call-id)
  (jv (string-append "{\"at\":1005,\"kind\":\"intent\",\"id\":\"" id
                     "\",\"effect\":{\"effect\":\"tool\",\"id\":\"" call-id
                     "\",\"type\":\"function\",\"function\":{\"name\":\"exec\",\"arguments\":\"{}\"}}}")))
(define (tool-receipt id content)
  (let ((text (if (jobj? content) (json-write-canonical content) content)))
    (jv (string-append "{\"at\":1006,\"kind\":\"receipt\",\"id\":\"" id
                       "\",\"duration_ms\":1,\"outcome\":{\"outcome\":\"tool\",\"ran\":true,\"error\":null,\"content\":"
                       (json-write-canonical text) "}}"))))
(define tool-call-receipt
  (jrec "{\"at\":1004,\"kind\":\"receipt\",\"id\":\"m1\",\"duration_ms\":1,\"outcome\":{\"outcome\":\"model\",\"status\":\"completed\",\"http_status\":200,\"response_provider\":null,\"response_model\":\"mock\",\"response_id\":null,\"prompt_tokens\":9,\"cached_tokens\":null,\"completion_tokens\":3,\"reasoning_tokens\":null,\"billing\":{\"status\":\"verified_zero\",\"reason\":\"local\"},\"text\":\"\",\"tool_calls\":[{\"id\":\"c1\",\"type\":\"function\",\"function\":{\"name\":\"exec\",\"arguments\":\"{}\"}}],\"raw\":\"\",\"error\":null}}"))
(check "next run tools"
       (let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt))))
         (let ((n (thread-next th)))
           (list (car n) (map (lambda (c) (jget c "id")) (cadr n)))))
       '(run-tools ("c1")))
(check "next call model when terms reach changed"
       (let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt terms-rec2))))
         (thread-next th))
       '(call-model))
(check "next call model after tool intent recorded"
       (let ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt
                                 (tool-intent "t1" "c1")))))
         (thread-next th))
       '(call-model))

(define ask-permission
  (jrec "{\"at\":1007,\"kind\":\"ask\",\"id\":\"q1\",\"ask_kind\":\"permission\",\"title\":\"Run?\",\"facts\":[[\"command\",\"rm x\"]],\"choices\":[[\"Yes\",\"run\"],[\"No\",\"stop\"]],\"waits\":\"command\"}"))
(define ask-choice
  (jrec "{\"at\":1007,\"kind\":\"ask\",\"id\":\"q1\",\"ask_kind\":\"choice\",\"title\":\"Which?\",\"choices\":[[\"A\",\"first\"]],\"waits\":\"answer\"}"))
(define answer-choice-0
  (jrec "{\"at\":1008,\"kind\":\"answer\",\"id\":\"q1\",\"choice\":0,\"text\":\"Yes\",\"granted\":\"exec\"}"))
(check "ask open"
       (let ((th (ok-thread (list open-rec ask-permission))))
         (list (thread-next th) (open-ask-id (thread-active-ask th))))
       '((wait-answer) "q1"))
(check "answer valid"
       (let ((th (ok-thread (list open-rec ask-permission answer-choice-0))))
         (thread-active-ask th))
       #f)
(check "answer no ask"
       (err-thread (list open-rec answer-choice-0))
       "stale_question: question \"q1\" is not open")
(check "answer wrong id"
       (err-thread (list open-rec ask-permission
                         (jrec "{\"kind\":\"answer\",\"id\":\"q2\",\"choice\":0,\"text\":\"Yes\"}")))
       "stale_question: question \"q2\" does not match the open question \"q1\"")
(check "answer choice out of range"
       (err-thread (list open-rec ask-permission
                         (jrec "{\"kind\":\"answer\",\"id\":\"q1\",\"choice\":2,\"text\":\"Yes\"}")))
       "invalid_choice: option 3 does not exist (1..=2)")
(check "permission free text rejected"
       (err-thread (list open-rec ask-permission
                         (jrec "{\"kind\":\"answer\",\"id\":\"q1\",\"text\":\"ok\"}")))
       "permission_requires_choice: permission requests require an explicit numbered choice; free text cannot grant consent")
(check "choice empty text rejected"
       (err-thread (list open-rec ask-choice
                         (jrec "{\"kind\":\"answer\",\"id\":\"q1\",\"text\":\"   \"}")))
       "empty_answer: provide a numbered choice or non-empty text")
(check "duplicate ask id rejected"
       (err-thread (list open-rec ask-choice
                         (jrec "{\"kind\":\"answer\",\"id\":\"q1\",\"choice\":0,\"text\":\"A\"}")
                         ask-choice))
       "duplicate question id rejected: q1")
(check "second open question rejected"
       (err-thread (list open-rec ask-choice
                         (jrec "{\"kind\":\"ask\",\"id\":\"q2\",\"ask_kind\":\"permission\",\"title\":\"Run?\",\"choices\":[[\"Yes\",\"run\"]],\"waits\":\"x\"}")))
       "cannot open a second question while another is unanswered")
(check "permission requires choices"
       (err-thread (list open-rec
                         (jrec "{\"kind\":\"ask\",\"id\":\"q1\",\"ask_kind\":\"permission\",\"title\":\"Run?\",\"waits\":\"x\"}")))
       "permission request must provide explicit numbered choices")
(check "withdraw wrong id"
       (err-thread (list open-rec ask-choice
                         (jrec "{\"kind\":\"withdraw\",\"id\":\"q2\",\"why\":\"stop\"}")))
       "stale_question: question \"q2\" does not match the open question \"q1\"")
(check "withdraw valid clears ask"
       (let ((th (ok-thread (list open-rec ask-choice
                                 (jrec "{\"kind\":\"withdraw\",\"id\":\"q1\",\"why\":\"stop\"}")))))
         (thread-active-ask th))
       #f)

;;; --- accounting ----------------------------------------------------------

(let* ((th (ok-thread
            (list open-rec terms-rec say-rec
                  (model-intent-id "s1") (model-receipt "s1" "completed" settled-billing "one")
                  (model-intent-id "s2") (model-receipt "s2" "completed" unknown-billing "two")
                  (model-intent-id "s3") (model-receipt "s3" "completed" plan-billing "three")
                  (model-intent-id "n1") (model-receipt "n1" "not_sent" zero-billing "")
                  (model-intent-id "x1"))))
       (calls (accounting-calls th #f))
       (sum (sum-of-calls calls))
       (sp (cdr (spend-of-thread th))))
  (check "accounting sum"
         (list (sum-settled (cdr sum)) (sum-unknown (cdr sum)) (sum-plan (cdr sum)))
         (list 100000000 2 1))
  (check "accounting not_sent excluded" (map-entry calls "n1") (cons "n1" #f))
  (check "accounting missing receipt unknown call" (call-billing (cdr (map-entry calls "x1"))) #f)
  (check "accounting calls present count" (length (calls-present calls)) 4)
  (check "spend settled" (spend-settled sp) 100000000)
  (check "spend unknown" (spend-unknown sp) 2)
  (check "spend largest" (spend-largest sp) 100000000)
  (check "spend estimate" (spend-estimate sp) (cons 'ok 300000000))
  (check "spend at stop line"
         (spend-is-at-stop-line sp "0.0001" "0.0003")
         (cons 'ok #t))
  (check "spend below stop line"
         (spend-is-at-stop-line sp "1.00" "1.00")
         (cons 'ok #f)))

(let* ((sp (make-spend 0 1 0 0 0 0)))
  (check "spend estimate none" (spend-estimate sp) (cons 'ok #f))
  (check "spend may send without consent"
         (car (spend-may-send-request sp "1.00" "5.00" #f)) 'err)
  (check "spend may send with consent"
         (spend-may-send-request sp "1.00" "5.00" #t) (cons 'ok #t)))

(let* ((th (ok-thread (list open-rec terms-rec say-rec
                            (model-intent-id "n1")
                            (model-receipt "n1" "not_sent" zero-billing ""))))
       (calls (accounting-calls th #f))
       (doc (cdr (cost-document calls))))
  (check "not_sent cost document empty rows" (jarr-items (jget doc "rows")) '())
  (check "not_sent cost total"
         (json-write-canonical (jget doc "total"))
         "{\"plan\":0,\"settled\":null,\"unknown\":0}"))

;;; --- context -------------------------------------------------------------

(let ((c (make-context #f 0 0 0)))
  (check "context default brief" (context-brief c #f) "empty")
  (check "context default words" (context-words c #f) "context empty")
  (check "context default warning" (context-warning c 100) #f))
(let ((c (make-context 205 0 0 0)))
  (check "context percent" (context-percent c 250) 82)
  (check "context brief percent" (context-brief c 250) "82%")
  (check "context words measured" (context-words c 250)
         "context 82% full: 205 of 250 tokens")
  (check "context warning nearly" (context-warning c 250) context-nearly)
  (check "context words no limit" (context-words c #f)
         "context 205 tokens, context size not set in the route"))
(let ((c (make-context 205 20 0 0)))
  (check "context percent mixed" (context-percent c 250) 90)
  (check "context words mixed" (context-words c 250)
         "context 90% full: 205 measured + about 20 of 250 tokens")
  (check "context brief mixed no limit" (context-brief c #f) "~225 tokens"))
(let ((c (make-context #f 241 0 0)))
  (check "context words estimate" (context-words c 250)
         "context 96% full: about 241 of 250 tokens")
  (check "context over warning"
         (context-warning (make-context #f 253 0 0) 250)
         context-over))
(let ((c (make-context #f 1 0 0)))
  (check "context below one percent brief" (context-brief c 1000) "<1%")
  (check "context below one percent words" (context-words c 1000)
         "context 0% full: about 1 of 1,000 tokens"))
(check "context round 999" (context-round 999) "999")
(check "context round 1000" (context-round 1000) "1k")
(check "context round 1150" (context-round 1150) "1.1k")
(check "context round 1250" (context-round 1250) "1.2k")
(check "context round 1500" (context-round 1500) "1.5k")
(check "context round 9999" (context-round 9999) "10k")
(check "context round 10000" (context-round 10000) "10k")
(check "context round 999499" (context-round 999499) "999k")
(check "context round 999500" (context-round 999500) "1M")
(check "context round 1050000" (context-round 1050000) "1.1M")
(check "context round 1500000" (context-round 1500000) "1.5M")
(check "context count commas" (count-with-commas 1234567) "1,234,567")
(check "context can shorten true"
       (context-can-be-shortened? (make-context 100 100 100 0)) #t)
(check "context can shorten false"
       (context-can-be-shortened? (make-context 100 0 1 0)) #f)

(let* ((big-output (make-string 400 #\x))
       (content (json-write-canonical
                 (jobj (list (cons "exit_code" (jnum "0"))
                             (cons "output" big-output)
                             (cons "omitted_bytes" (jnum "5"))))))
       (tool-rec (tool-receipt "t1" content))
       (c0 (make-context #f 0 0 0))
       (c1 (context-take c0 tool-rec))
       (short (shortened content #t)))
  (check-true "shortened produces text" (string? short))
  (check-contains "shortened wording" short "400 bytes")
  (check-contains "shortened omitted wording" short "plus 5 previously truncated bytes")
  (check-contains "shortened by user wording" short "omitted by the user")
  (check-false "shortened removes omitted_bytes"
               (str-find short "omitted_bytes" 0))
  (check-true "shortened saves output tokens" (> (context-outputs c1) 0))
  (check-true "shortened rest reduced"
              (< (context-rest c1) (div-ceil (utf8-byte-length content) 4)))
  (check "shortened math"
         (let* ((clen (utf8-byte-length content))
                (slen (utf8-byte-length short))
                (saved (quotient (- clen slen) 4)))
           (list (context-outputs c1) (context-rest c1) saved))
         (list (quotient (- (utf8-byte-length content) (utf8-byte-length short)) 4)
               (- (div-ceil (utf8-byte-length content) 4)
                  (quotient (- (utf8-byte-length content) (utf8-byte-length short)) 4))
               (quotient (- (utf8-byte-length content) (utf8-byte-length short)) 4))))

(let* ((c0 (context-take (make-context #f 0 0 0)
                         (jrec "{\"kind\":\"say\",\"text\":\"abcd\",\"pictures\":[{\"name\":\"a\",\"kind\":\"image/png\",\"data\":\"\"}]}")))
       (c1 (context-take c0 (jrec "{\"kind\":\"shortened\",\"kept\":{\"after\":0,\"tokens\":1000}}"))))
  (check "context say picture" (list (context-estimated c0) (context-outputs c0))
         (list 2001 2000))
  (check "context shortened kept" (list (context-outputs c1) (context-estimated c1))
         (list 1000 1001)))

;;; --- events --------------------------------------------------------------

(define (event-tags lines)
  (map (lambda (line)
         (let ((p (json-parse line)))
           (jget (cdr p) "event")))
       lines))

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec
                           (model-receipt "m1" "completed" settled-billing "one"))))
       (lines (events-lines th)))
  (check "events tags" (event-tags lines)
         '("began" "terms" "said" "model" "request" "reply" "finished"))
  (let ((reply (jv (list-ref lines 5))))
    (check "reply cost" (json-write-canonical (jget reply "cost"))
           "{\"kind\":\"settled\",\"picos\":100000000}")
    (check "reply context measured" (jget reply "context_measured") (jnum "13"))))

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec)))
       (lines (events-lines th)))
  (check "events missing receipt"
         (event-tags lines)
         '("began" "terms" "said" "model" "request" "lost" "stopped"))
  (check "lost why field"
         (jget (jv (list-ref lines 5)) "why")
         "request interrupted; delivery and cost unknown"))

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec
                           (model-receipt "m1" "not_sent" zero-billing ""))))
       (lines (events-lines th))
       (failed (jv (list-ref lines 5))))
  (check "not_sent failed event"
         (list (jget failed "id") (jget failed "not_sent") (jget failed "why"))
         (list "m1" 'true "the last request returned no usable response")))

(let* ((th (ok-thread (list open-rec terms-rec ask-permission answer-choice-0)))
       (lines (events-lines th))
       (answered (jv (list-ref lines 3))))
  (check "answered choice one based" (jget answered "choice") (jnum "1"))
  (check "answered granted" (jget answered "granted") "exec"))

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt
                           (tool-intent "t1" "c1")
                           (tool-receipt "t1" (jv "{\"exit_code\":0,\"output\":\"hi\\n\"}")))))
       (lines (events-lines th)))
  (check "tool events tags" (event-tags lines)
         '("began" "terms" "said" "model" "request" "reply" "tool" "tool_end" "stopped"))
  (let ((te (jv (list-ref lines 7))))
    (check "tool_end ok" (jget te "ok") 'true)
    (check "tool_end exit code" (jget te "exit_code") (jnum "0"))
    (check "tool_end end" (jget te "end") "exit 0")
    (check "tool_end output" (jget te "output") "hi\n")
    (check "tool_end used" (jget te "used") 'null)))

;;; --- request reconstruction ---------------------------------------------

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec)))
       (body (rebuild-request th 3)))
  (check "simple request ok" (car body) 'ok)
  (check "simple request body" (cdr body)
         "{\"messages\":[{\"content\":\"Be brief.\",\"role\":\"system\"},{\"content\":\"hi\",\"role\":\"user\"}],\"model\":\"mock\",\"stream\":false}"))

(let* ((th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt
                           (tool-intent "t1" "c1")
                           (tool-receipt "t1" (jv "{\"exit_code\":0,\"output\":\"hi\\n\"}"))
                           (model-intent-id "m2"))))
       (body (rebuild-request th 7)))
  (check "tool request ok" (car body) 'ok)
  (check-contains "tool request assistant tool_calls" (cdr body) "\"tool_calls\":[")
  (check-contains "tool request tool role" (cdr body) "\"role\":\"tool\"")
  (check-contains "tool request tool content" (cdr body) "\"content\":\"{\\\"exit_code\\\":0,\\\"output\\\":\\\"hi\\\\n\\\"}\""))

(let* ((th (ok-thread (list open-rec terms-rec say-rec
                           (jv "{\"kind\":\"intent\",\"id\":\"v1\",\"effect\":{\"effect\":\"model\",\"api\":\"chat\",\"base_url\":\"http://x/v1\",\"system\":null,\"params\":{\"model\":\"m\"},\"request_sha256\":\"x\",\"reserved\":0}}")))))
  (check "V1 request fails clearly"
         (let ((r (rebuild-request th 3)))
           (list (car r) (str-find (cdr r) "unsupported prompt_version" 0)))
         (list 'err 0)))

(let* ((th (ok-thread (list open-rec terms-rec say-rec
                           (jv "{\"kind\":\"intent\",\"id\":\"r1\",\"effect\":{\"effect\":\"model\",\"api\":\"responses\",\"base_url\":\"https://api.openai.com/v1\",\"system\":null,\"params\":{\"model\":\"m\",\"prompt_version\":2},\"request_sha256\":\"x\",\"reserved\":0}}")))))
  (check-contains "unsupported API fails clearly"
                  (cdr (rebuild-request th 3)) "unsupported API"))

(let* ((th (ok-thread (list open-rec terms-rec
                           (jrec "{\"kind\":\"say\",\"text\":\"run\",\"piped\":\"a</b\"}")
                           model-intent-rec))))
  (check-contains "piped request escaping"
                  (cdr (rebuild-request th 3)) "<stdin>\\na<\\\\/b\\n</stdin>"))

(let* ((th (ok-thread (list open-rec terms-rec
                           (jrec "{\"kind\":\"undone\",\"files\":[\"a.txt\",\"b.txt\"],\"asked\":\"fix it\",\"commands\":[]}")
                           model-intent-rec))))
  (check-contains "undone request wording"
                  (cdr (rebuild-request th 3))
                  "the file changes from \\\"fix it\\\" were undone. The following files were restored to their previous state: a.txt, b.txt"))

(let* ((th (ok-thread (list open-rec terms-rec
                           (jrec "{\"kind\":\"say\",\"text\":\"open\",\"offers\":[\"https://a.example\"]}")
                           model-intent-rec))))
  (check-contains "offers request wording"
                  (cdr (rebuild-request th 3))
                  "URLs provided by the user that you can open by number]\\n⟦1⟧ https://a.example"))

(let* ((big (make-string 400 #\z))
       (th (ok-thread (list open-rec terms-rec say-rec model-intent-rec tool-call-receipt
                           (tool-intent "t1" "c1")
                           (tool-receipt "t1"
                                         (jobj (list (cons "exit_code" (jnum "0"))
                                                     (cons "output" big))))
                           (jrec "{\"kind\":\"shortened\"}")
                           (model-intent-id "m2"))))
       (body (rebuild-request th 8)))
  (check "shortened request ok" (car body) 'ok)
  (check-contains "shortened request notice" (cdr body)
                  "omitted by the user to free context"))

(let* ((last-intent
        (jv "{\"kind\":\"intent\",\"id\":\"m1\",\"effect\":{\"effect\":\"model\",\"api\":\"chat\",\"base_url\":\"http://127.0.0.1:9/v1\",\"billing\":\"metered\",\"system\":\"Be brief.\",\"params\":{\"model\":\"mock\",\"prompt_version\":2,\"stream\":false,\"last\":\"ANSWER NOW\"},\"request_sha256\":\"x\",\"reserved\":0}}"))
       (th (ok-thread (list open-rec terms-rec say-rec last-intent)))
       (body (cdr (rebuild-request th 3))))
  (check-contains "last instruction appended to user turn" body
                  "hi\\n\\nANSWER NOW")
  (check-false "last instruction not sent as parameter" (str-find body "\"last\"" 0)))

;;; --- torn and corrupt tails ---------------------------------------------

(let* ((stream (cdr (ipc-parse
                     (string-append "SKIPC1\n"
                                    "F 1 1000 " (sha 0) " "
                                    (ipc-write-value open-rec) "\n"
                                    "F 2 1001 " (sha 1) " "
                                    (ipc-write-value terms-rec) "\n"
                                    "T torn 100 6f6f7073\nZ\n"))))
       (rr (replay-ipc stream))
       (th (replay-result-thread rr)))
  (check "torn tail state" (replay-result-tail-state rr) 'torn)
  (check "torn tail records" (length (thread-records th)) 2)
  (check "torn tail events" (event-tags (events-lines th)) '("began" "terms")))

(let* ((stream (cdr (ipc-parse "SKIPC1\nT corrupt 0 6f6f7073\nZ\n")))
       (rr (replay-ipc stream)))
  (check "corrupt tail state" (replay-result-tail-state rr) 'corrupt)
  (check "corrupt tail events" (events-lines (replay-result-thread rr)) '()))

(let* ((stream (cdr (ipc-parse
                     (string-append "SKIPC1\n"
                                    "F 1 1000 " (sha 0) " " (ipc-write-value open-rec) "\n"
                                    "F 2 1001 " (sha 1) " " (ipc-write-value terms-rec) "\n"
                                    "F 3 1002 " (sha 2) " " (ipc-write-value model-intent-rec) "\n"
                                    "F 4 1003 " (sha 3) " " (ipc-write-value model-intent-rec) "\n"
                                    "T clean 400\nZ\n"))))
       (rr (replay-ipc stream))
       (th (replay-result-thread rr)))
  (check "replay stops at invalid record" (length (thread-records th)) 3)
  (check-true "replay error detail"
              (str-find (replay-result-tail-detail rr) "duplicate effect id rejected" 0)))

;;; --- summary -------------------------------------------------------------

(display (number->string tests-run)) (display " checks, ")
(display (number->string tests-failed)) (display " failed") (newline)
(if (> tests-failed 0) (exit 1) (exit 0))
