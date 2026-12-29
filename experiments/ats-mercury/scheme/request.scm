;;; Historical request reconstruction for the Chat Completions API (V2 core).

(define (request-fail msg)
  (raise (cons 'request-error msg)))

(define (prompt-version-from-params params)
  (if (not (jobj? params))
      (request-fail "request parameters are not an object")
      (if (not (jhas? params "prompt_version"))
          1
          (let ((raw (jget params "prompt_version")))
            (if (jnull? raw)
                1
                (let ((n (j-u64-value raw)))
                  (cond ((equal? n 1) 1)
                        ((equal? n 2) 2)
                        (else (request-fail
                               (string-append "unsupported prompt_version: "
                                              (json-write-canonical raw)))))))))))

(define (request-of-model req)
  (let ((x (jget (jget req "params") "model")))
    (if x x 'null)))

(define (jget-or-null v key)
  (let ((x (jget v key)))
    (if x x 'null)))

(define (json-equal? a b)
  (string=? (json-write-canonical a) (json-write-canonical b)))

(define (request-fits? req system tools version)
  (let* ((r-system (let ((s (jget req "system")))
                     (if (string? s) s #f)))
         (r-tools (jget-or-null (jget req "params") "tools"))
         (want-tools (if tools tools 'null))
         (r-version
          (guard (e (#t #f))
            (prompt-version-from-params (jget req "params")))))
    (and (equal? r-system system)
         (json-equal? r-tools want-tools)
         (equal? r-version version))))

(define (contains-substring? s needle)
  (and (str-find s needle 0) #t))

;;; --- turns ---------------------------------------------------------------

(define-record-type turn-user
  (fields text pictures))

(define-record-type turn-reply
  (fields outcome asked))

(define-record-type turn-answer
  (fields call content))

(define (omitted-images-v2 names by-user)
  (let ((actor (if by-user "the user" "Skein")))
    (string-append "\n\n[from Skein: " actor
                   " omitted the attached images to free context: "
                   (str-join names ", ") "]")))

(define (undone-changes-v2 asked files)
  (string-append "[from Skein, not from the user: the file changes from "
                 (string-escape-rust-debug asked)
                 " were undone. The following files were restored to their previous state: "
                 (str-join files ", ") "]"))

(define (describe-addresses-v2 offers before)
  (let ((prefix "[from Skein: URLs provided by the user that you can open by number]"))
    (let loop ((os offers) (i 0) (pieces (list prefix)))
      (if (null? os)
          (apply string-append (reverse pieces))
          (loop (cdr os)
                (+ i 1)
                (cons (string-append "\n⟦" (number->string (+ before i 1))
                                     "⟧ " (car os))
                      pieces))))))

(define (ask-record->open-ask r)
  (let* ((facts (let ((x (jget r "facts"))) (if (jarr? x) (jarr-items x) '())))
         (choices (let ((x (jget r "choices"))) (if (jarr? x) (jarr-items x) '())))
         (tool-id (let ((x (jget r "tool_intent_id")))
                    (if (or (not x) (jnull? x)) #f x))))
    (make-open-ask (jget r "id")
                   (jget r "ask_kind")
                   (jget r "title")
                   facts choices
                   (jget r "waits")
                   tool-id)))

(define (format-answer-for-model open choice text)
  (let* ((kind (open-ask-kind open))
         (fields
          (append
           (list (cons "question_id" (open-ask-id open))
                 (cons "kind" kind)
                 (cons "text" text))
           (if choice
               (let* ((idx choice)
                      (choices (open-ask-choices open))
                      (entry (if (< idx (length choices))
                                 (list-ref choices idx)
                                 #f))
                      (label (if (and entry (jarr? entry)
                                      (> (length (jarr-items entry)) 0))
                                 (car (jarr-items entry))
                                 #f)))
                 (append
                  (list (cons "choice_number" (jint (+ idx 1))))
                  (if label (list (cons "choice_label" label)) '())))
               '()))))
    (json-write-canonical (jobj fields))))

(define (unknown-tool-content)
  (json-write-canonical
   (jobj (list (cons "error" "outcome_unknown: the run stopped during this call; it was not repeated")))))

(define (not-run-tool-content)
  (json-write-canonical
   (jobj (list (cons "error" "not_run: the run stopped before this call")))))

(define (tool-answer after call-id)
  ;; Returns (cons offset-or-#f content-string).
  (let ((intent (tool-intent-in after call-id)))
    (if (not intent)
        (cons #f (not-run-tool-content))
        (let* ((answers (answers-list after))
               (result
                (let loop ((rs answers) (i 0))
                  (cond
                    ((null? rs) #f)
                    ((and (equal? (jget (car rs) "kind") "receipt")
                          (equal? (jget (car rs) "id") intent)
                          (let ((o (jget (car rs) "outcome")))
                            (equal? (jget o "outcome") "tool")))
                     (let ((o (jget (car rs) "outcome")))
                       (list i (jget o "content"))))
                    (else (loop (cdr rs) (+ i 1)))))))
          (if result
              (cons (car result) (cadr result))
              ;; Crash-recovery fallback for ask_user.
              (let loop ((rs answers) (i 0) (matched #f))
                (if (null? rs)
                    (cons #f (unknown-tool-content))
                    (let* ((r (car rs))
                           (kind (jget r "kind")))
                      (cond
                        ((and (equal? kind "ask")
                              (equal? (let ((x (jget r "tool_intent_id")))
                                        (if (or (not x) (jnull? x)) #f x))
                                      intent))
                         (loop (cdr rs) (+ i 1) (ask-record->open-ask r)))
                        ((and (equal? kind "answer") matched
                              (equal? (open-ask-id matched) (jget r "id")))
                         (let ((choice (j-u64-value (jget r "choice")))
                               (text (jget r "text")))
                           (cons i (format-answer-for-model matched choice text))))
                        ((and (equal? kind "withdraw") matched
                              (equal? (open-ask-id matched) (jget r "id")))
                         (cons i (json-write-canonical
                                  (jobj (list (cons "error"
                                                    (string-append "stopped_by_owner: "
                                                                   (jget r "why"))))))))
                        (else (loop (cdr rs) (+ i 1) matched)))))))))))

(define (tell-last turns told)
  (if (not told)
      turns
      (if (null? turns)
          (list (make-turn-user told '()))
          (let* ((rev (reverse turns))
                 (last (car rev)))
            (if (turn-user? last)
                (reverse (cons (make-turn-user
                                (string-append (turn-user-text last) "\n\n" told)
                                (turn-user-pictures last))
                               (cdr rev)))
                (append turns (list (make-turn-user told '()))))))))

(define (turns-for records version)
  (if (not (= version 2))
      (request-fail "unsupported prompt_version: 1 (historical V1 prompt templates are not implemented)"))
  (let* ((ls (last-shortened records))
         (short (if ls (list-ref ls 1) 0))
         (by-user (if ls (list-ref ls 2) #t))
         (n (length records)))
    (let loop ((rs records) (i 0) (numbers 0) (acc '()))
      (if (null? rs)
          (reverse acc)
          (let* ((r (car rs))
                 (kind (jget r "kind"))
                 (after (list-drop records (+ i 1))))
            (cond
              ((equal? kind "say")
               (let* ((text (jget r "text"))
                      (by (let ((b (jget r "by"))) (if (string? b) b #f)))
                      (piped (let ((p (jget r "piped"))) (if (string? p) p #f)))
                      (offers (let ((o (jget r "offers")))
                                (if (jarr? o) (jarr-items o) '())))
                      (pictures (let ((p (jget r "pictures")))
                                  (if (jarr? p) (jarr-items p) '())))
                      (words
                       (let ((w text))
                         (let ((w (if piped
                                      (if (equal? by "lead")
                                          (string-append w "\n\n" piped)
                                          (string-append w "\n\n<stdin>\n"
                                                         (str-replace-all piped "</" "<\\/")
                                                         "\n</stdin>"))
                                      w)))
                           (let ((w (if (not (null? offers))
                                        (string-append
                                         w "\n\n"
                                         (describe-addresses-v2 offers numbers))
                                        w)))
                             (let ((w (if (and (< i short) (not (null? pictures)))
                                          (string-append
                                           w
                                           (omitted-images-v2
                                            (map (lambda (p) (jget p "name")) pictures)
                                            by-user))
                                          w)))
                               w)))))
                      (numbers (+ numbers (length offers))))
                 ;; User-requested subagents are not reconstructed here.
                 (let ((answers (answers-list after)))
                   (if (let loop ((as answers))
                         (cond ((null? as) #f)
                               ((and (equal? (jget (car as) "kind") "intent")
                                     (equal? (jget (jget (car as) "effect") "effect") "tool"))
                                #t)
                               (else (loop (cdr as)))))
                       (request-fail "unsupported request feature: user-requested subagent results")
                       (loop (cdr rs) (+ i 1) numbers
                             (cons (make-turn-user words
                                                   (if (< i short) '() pictures))
                                   acc))))))
              ((or (equal? kind "page") (equal? kind "search"))
               (let ((links (let ((l (jget r "links")))
                              (if (jarr? l) (jarr-items l) '()))))
                 (loop (cdr rs) (+ i 1) (+ numbers (length links)) acc)))
              ((equal? kind "undone")
               (let ((files (let ((f (jget r "files")))
                              (if (jarr? f) (jarr-items f) '())))
                     (asked (jget r "asked")))
                 (loop (cdr rs) (+ i 1) numbers
                       (cons (make-turn-user (undone-changes-v2 asked files) '())
                             acc))))
              ((and (equal? kind "receipt")
                    (let ((o (jget r "outcome")))
                      (and (equal? (jget o "outcome") "model")
                           (equal? (jget o "status") "completed"))))
               (let* ((outcome (jget r "outcome"))
                      (asked
                       (let loop ((prev (reverse (list-take records i))))
                         (if (null? prev)
                             #f
                             (let ((p (car prev)))
                               (if (and (equal? (jget p "kind") "intent")
                                        (equal? (jget (jget p "effect") "effect") "model"))
                                   (jget p "effect")
                                   (loop (cdr prev)))))))
                      (told (let ((last (jget (jget asked "params") "last")))
                              (if (string? last) last #f)))
                      (ordered (tell-last (reverse acc) told))
                      (ordered (append ordered (list (make-turn-reply outcome asked))))
                      (calls (let ((cs (jget outcome "tool_calls")))
                               (if (jarr? cs) (jarr-items cs) '()))))
                 (let loop-calls ((cs calls) (ordered ordered))
                   (if (null? cs)
                       (loop (cdr rs) (+ i 1) numbers (reverse ordered))
                       (let* ((call (car cs))
                              (ans (tool-answer after (jget call "id")))
                              (at (car ans))
                              (whole (cdr ans))
                              (is-out (and at (< (+ i 1 at) short)))
                              (content (if is-out
                                           (let ((sh (shortened-for whole by-user version)))
                                             (if sh sh whole))
                                           whole)))
                         (loop-calls (cdr cs)
                                     (append ordered
                                             (list (make-turn-answer call content)))))))))
              (else (loop (cdr rs) (+ i 1) numbers acc))))))))

(define (sent-turns records params)
  (let ((version (prompt-version-from-params params)))
    (let ((all (turns-for records version)))
      (let ((told (let ((x (jget params "last")))
                    (if (string? x) x #f))))
        (tell-last all told)))))

;;; --- chat rendering ------------------------------------------------------

(define (tool-call-json call)
  (let ((fn (jget call "function")))
    (jobj (list (cons "id" (jget call "id"))
                (cons "type" (jget call "type"))
                (cons "function"
                      (jobj (list (cons "name" (jget fn "name"))
                                  (cons "arguments" (jget fn "arguments")))))))))

(define (chat-message-text role content)
  (jobj (list (cons "role" role)
              (cons "content" content))))

(define (chat-message-user text pictures)
  (if (null? pictures)
      (chat-message-text "user" text)
      (let* ((parts
              (append
               (let loop ((ps pictures) (acc '()))
                 (if (null? ps)
                     (reverse acc)
                     (let* ((p (car ps))
                            (name (jget p "name"))
                            (kind (jget p "kind"))
                            (data (jget p "data"))
                            (label (string-append "[picture: " name "]"))
                            (url (string-append "data:" kind ";base64," data)))
                       (loop (cdr ps)
                             (cons (jobj (list (cons "type" "image_url")
                                               (cons "image_url"
                                                     (jobj (list (cons "url" url))))))
                                   (cons (jobj (list (cons "type" "text")
                                                     (cons "text" label)))
                                         acc))))))
               (list (jobj (list (cons "type" "text")
                                 (cons "text" text)))))))
        (jobj (list (cons "role" "user")
                    (cons "content" (jarr parts)))))))

(define (chat-render base-url system params records)
  (let* ((version (prompt-version-from-params params))
         (turns (sent-turns records params))
         (model-v (jget-or-null params "model"))
         (bound (and (string? model-v) (contains-substring? model-v "claude")))
         (requires-reasoning (string=? (config-host base-url) "api.deepseek.com"))
         (tools (let ((t (jget params "tools")))
                  (if t t 'null)))
         (changed
          (let loop ((ts turns) (i 0) (found #f))
            (if (null? ts)
                found
                (let ((t (car ts)))
                  (if (and (turn-reply? t)
                           (turn-reply-asked t)
                           bound
                           (json-equal? (request-of-model (turn-reply-asked t)) (request-of-model-params model-v))
                           (not (request-fits? (turn-reply-asked t) system tools version)))
                      (loop (cdr ts) (+ i 1) i)
                      (loop (cdr ts) (+ i 1) found))))))
         (short
          (if (not bound)
              #f
              (let ((ls (last-shortened records)))
                (if (not ls)
                    #f
                    (let* ((idx (car ls))
                           (prefix (list-take records idx))
                           (len (length (turns-for prefix version))))
                      (if (> len 0) (- len 1) #f))))))
         (changed (cond ((and changed short) (max changed short))
                        (changed changed)
                        (short short)
                        (else #f))))
    (let* ((system-msg (if (and system (not (string=? system "")))
                           (list (chat-message-text "system" system))
                           '()))
           (turn-msgs
            (let loop ((ts turns) (i 0) (acc '()))
              (if (null? ts)
                  (reverse acc)
                  (let ((t (car ts)))
                    (cond
                      ((turn-user? t)
                       (loop (cdr ts) (+ i 1)
                             (cons (chat-message-user (turn-user-text t)
                                                      (turn-user-pictures t))
                                   acc)))
                      ((turn-reply? t)
                       (let* ((m (turn-reply-outcome t))
                              (asked (turn-reply-asked t))
                              (calls (let ((cs (jget m "tool_calls")))
                                       (if (jarr? cs) (jarr-items cs) '())))
                              (text (jget m "text"))
                              (base
                               (if (null? calls)
                                   (chat-message-text "assistant" text)
                                   (let ((fields (list (cons "role" "assistant"))))
                                     (if (not (string=? text ""))
                                         (set! fields (append fields (list (cons "content" text)))))
                                     (set! fields
                                           (append fields
                                                   (list (cons "tool_calls"
                                                               (jarr (map tool-call-json calls))))))
                                     (jobj fields))))
                              (items (let ((xs (jget m "items")))
                                       (if (jarr? xs) (jarr-items xs) '())))
                              (kept
                               (if (and asked
                                        (json-equal? (request-of-model asked)
                                                     (request-of-model-params model-v))
                                        (or (not changed) (> i changed)))
                                   (let ((details
                                          (let loop ((xs items) (ds '()))
                                            (if (null? xs)
                                                (reverse ds)
                                                (let ((it (car xs)))
                                                  (if (and (jobj? it)
                                                           (string? (jget it "type"))
                                                           (str-prefix? (jget it "type") "reasoning."))
                                                      (loop (cdr xs) (cons it ds))
                                                      (loop (cdr xs) ds)))))))
                                     (let ((thought
                                            (if (null? details)
                                                (let loop ((xs items))
                                                  (if (null? xs)
                                                      #f
                                                      (let ((it (car xs)))
                                                        (if (and (jobj? it)
                                                                 (equal? (jget it "type") "reasoning_content")
                                                                 (string? (jget it "text")))
                                                            it
                                                            (loop (cdr xs))))))
                                                #f)))
                                       (list details
                                             (if thought (jget thought "text") #f))))
                                   (list '() #f)))
                              (details (car kept))
                              (reasoning-content (cadr kept))
                              (base
                               (if (not (null? details))
                                   (jobj (append (jobj-fields base)
                                                 (list (cons "reasoning_details" (jarr details)))))
                                   base))
                              (base
                               (if reasoning-content
                                   (jobj (append (jobj-fields base)
                                                 (list (cons "reasoning_content" reasoning-content))))
                                   base))
                              (base
                               (if (and requires-reasoning (not reasoning-content))
                                   (jobj (append (jobj-fields base)
                                                 (list (cons "reasoning_content" ""))))
                                   base)))
                         (loop (cdr ts) (+ i 1) (cons base acc))))
                      ((turn-answer? t)
                       (let* ((call (turn-answer-call t))
                              (content (turn-answer-content t))
                              (fn (jget call "function"))
                              (msg (jobj (list (cons "role" "tool")
                                               (cons "content" content)
                                               (cons "tool_call_id" (jget call "id"))
                                               (cons "name" (jget fn "name"))))))
                         (loop (cdr ts) (+ i 1) (cons msg acc))))
                      (else (loop (cdr ts) (+ i 1) acc))))))))
      (append system-msg turn-msgs))))

(define (request-of-model-params model-v)
  model-v)

;;; --- request body --------------------------------------------------------

(define (request-body-chat base-url system params records)
  (let* ((messages (chat-render base-url system params records))
         (wire-fields
          (let loop ((fs (jobj-fields params)) (acc '()))
            (if (null? fs)
                (reverse acc)
                (let ((k (caar fs)))
                  (if (or (string=? k "last")
                          (string=? k "prompt_version")
                          (string=? k "messages"))
                      (loop (cdr fs) acc)
                      (loop (cdr fs) (cons (car fs) acc)))))))
         (body (jobj (cons (cons "messages" (jarr messages)) wire-fields))))
    (json-write-canonical body)))

(define (rebuild-request thread index)
  (guard (e ((and (pair? e) (eq? (car e) 'request-error))
             (cons 'err (cdr e)))
            (#t (cons 'err "request reconstruction failed")))
    (let ((records (thread-records thread)))
      (if (or (< index 0) (>= index (length records)))
          (cons 'err (string-append "record " (number->string index)
                                    " is not a model intent"))
          (let ((r (list-ref records index)))
            (if (not (and (equal? (jget r "kind") "intent")
                          (equal? (jget (jget r "effect") "effect") "model")))
                (cons 'err (string-append "record " (number->string index)
                                          " is not a model intent"))
                (let* ((m (jget r "effect"))
                       (api (let ((a (jget m "api"))) (if (string? a) a "chat")))
                       (params (jget m "params"))
                       (system (let ((s (jget m "system")))
                                 (if (string? s) s #f)))
                       (base-url (jget m "base_url")))
                  (if (not (string=? api "chat"))
                      (cons 'err (string-append "unsupported API: " api
                                                " (only chat is implemented)"))
                      (let ((version (prompt-version-from-params params)))
                        (if (= version 1)
                            (cons 'err "unsupported prompt_version: 1 (historical V1 prompt templates are not implemented)")
                            (let ((before (list-take records index)))
                              (cons 'ok (request-body-chat base-url system params before)))))))))))))
