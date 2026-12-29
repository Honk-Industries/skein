;;; Exact pico-dollar arithmetic, billing outcomes, and sums.
;;; All money values are Scheme exact integers. No floating point is used.

(define pico-per-usd 1000000000000)
(define pico-zero 0)

(define (pico-valid? p)
  (and (integer? p) (>= p 0) (<= p i128-max)))

(define (pico-from-picos p)
  (cond ((< p 0) (cons 'err (string-append "negative USD amount rejected: "
                                           (number->string p) " picos")))
        ((> p i128-max) (cons 'err (string-append "USD amount exceeds i128 bound: "
                                                  (number->string p) " picos")))
        (else (cons 'ok p))))

(define (pico-checked-add a b)
  (let ((sum (+ a b)))
    (if (> sum i128-max)
        (cons 'err "PicoUsd addition overflow")
        (cons 'ok sum))))

(define (pico-checked-mul10 p)
  (if (> p (quotient i128-max 10))
      (cons 'err "USD scale overflow")
      (cons 'ok (* p 10))))

(define (ascii-downcase s)
  (list->string
   (map (lambda (c)
          (let ((n (char->integer c)))
            (if (and (>= n 65) (<= n 90))
                (integer->char (+ n 32))
                c)))
        (string->list s))))

(define (all-ascii-digits? s)
  (let loop ((i 0))
    (or (= i (string-length s))
        (let ((c (string-ref s i)))
          (and (char>=? c #\0) (char<=? c #\9)
               (loop (+ i 1)))))))

(define (parse-exponent-text s)
  (if (= (string-length s) 0)
      (cons 'err "malformed USD exponent")
      (let* ((first (string-ref s 0))
             (rest (if (or (char=? first #\+) (char=? first #\-))
                       (substring s 1 (string-length s))
                       s))
             (neg (char=? first #\-)))
        (if (not (all-ascii-digits? rest))
            (cons 'err "malformed USD exponent")
            (let ((n (parse-uint-string rest)))
              (if (> n 2147483648)
                  (cons 'err "malformed USD exponent")
                  (let ((signed (if neg (- n) n)))
                    (if (or (< signed -30) (> signed 18))
                        (cons 'err "USD exponent out of safe range")
                        (cons 'ok signed)))))))))

(define (parse-decimal-str raw ceil-round)
  ;; Returns (cons 'ok picos) or (cons 'err message).
  (let ((trimmed (str-trim raw)))
    (cond
      ((string=? trimmed "") (cons 'err "empty USD string"))
      ((str-prefix? trimmed "-")
       (cons 'err (string-append "negative USD rejected: \"" trimmed "\"")))
      (else
       (let* ((unsigned (if (str-prefix? trimmed "+")
                            (substring trimmed 1 (string-length trimmed))
                            trimmed))
              (lower (ascii-downcase unsigned)))
         (cond
           ((or (string=? lower "nan") (string=? lower "inf") (string=? lower "infinity"))
            (cons 'err (string-append "non-finite USD rejected: \"" unsigned "\"")))
           (else
            (let* ((e-index (let loop ((i 0))
                              (if (>= i (string-length lower))
                                  #f
                                  (if (char=? (string-ref lower i) #\e)
                                      i
                                      (loop (+ i 1))))))
                   (mantissa (if e-index (substring unsigned 0 e-index) unsigned))
                   (exponent-result
                    (if e-index
                        (parse-exponent-text (substring unsigned (+ e-index 1)
                                                        (string-length unsigned)))
                        (cons 'ok 0))))
              (if (eq? (car exponent-result) 'err)
                  (cons 'err (string-append (cdr exponent-result) ": \"" unsigned "\""))
                  (let* ((exponent (cdr exponent-result))
                         (dot (str-split-once mantissa "."))
                         (int-part (if dot (car dot) mantissa))
                         (frac-part (if dot (cdr dot) "")))
                    (if (or (and (string=? int-part "") (string=? frac-part ""))
                            (not (all-ascii-digits? int-part))
                            (not (all-ascii-digits? frac-part)))
                        (cons 'err (string-append "malformed decimal USD: \"" unsigned "\""))
                        (let* ((digits (string-append int-part frac-part))
                               (trimmed-digits
                                (let loop ((i 0))
                                  (if (and (< i (string-length digits))
                                           (char=? (string-ref digits i) #\0))
                                      (loop (+ i 1))
                                      (substring digits i (string-length digits))))))
                          (if (string=? trimmed-digits "")
                              (cons 'ok 0)
                              (let ((digit-value (parse-uint-string trimmed-digits)))
                                (if (> digit-value i128-max)
                                    (cons 'err (string-append "USD integer overflow: \""
                                                              unsigned "\""))
                                    (let ((shift (+ exponent (- (string-length frac-part)) 12)))
                                      (if (>= shift 0)
                                          (let loop ((n 0) (val digit-value))
                                            (if (= n shift)
                                                (cons 'ok val)
                                                (let ((m (pico-checked-mul10 val)))
                                                  (if (eq? (car m) 'err)
                                                      (cons 'err (string-append (cdr m)
                                                                                ": \"" unsigned "\""))
                                                      (loop (+ n 1) (cdr m))))))
                                          (let ((drop (- shift))
                                                (len (string-length trimmed-digits)))
                                            (if (>= drop len)
                                                (if ceil-round
                                                    (cons 'ok 1)
                                                    (cons 'err (string-append
                                                                "USD precision finer than 1e-12 rejected: \""
                                                                unsigned "\"")))
                                                (let* ((keep-len (- len drop))
                                                       (keep-str (substring trimmed-digits 0 keep-len))
                                                       (dropped (substring trimmed-digits keep-len len))
                                                       (nonzero-dropped
                                                        (let loop ((i 0))
                                                          (or (= i (string-length dropped))
                                                              (and (not (char=? (string-ref dropped i) #\0))
                                                                   #t)
                                                              (loop (+ i 1)))))
                                                       (keep-value (parse-uint-string keep-str)))
                                                  (cond
                                                    ((and nonzero-dropped (not ceil-round))
                                                     (cons 'err (string-append
                                                                 "USD precision finer than 1e-12 rejected: \""
                                                                 unsigned "\"")))
                                                    ((> keep-value i128-max)
                                                     (cons 'err (string-append
                                                                 "USD integer overflow: \""
                                                                 unsigned "\"")))
                                                    ((and nonzero-dropped ceil-round)
                                                     (let ((rounded (+ keep-value 1)))
                                                       (if (> rounded i128-max)
                                                           (cons 'err (string-append
                                                                       "USD ceiling overflow: \""
                                                                       unsigned "\""))
                                                           (cons 'ok rounded))))
                                                    (else (cons 'ok keep-value)))))))))))))))))))))))

(define (pico-to-decimal-string p)
  (let* ((whole (quotient p pico-per-usd))
         (frac (remainder p pico-per-usd))
         (whole-str (number->string whole)))
    (if (= frac 0)
        (string-append whole-str ".00")
        (let* ((frac-raw (number->string frac))
               (pad (let loop ((s frac-raw) (n (- 12 (string-length frac-raw))))
                      (if (= n 0)
                          s
                          (loop (string-append "0" s) (- n 1)))))
               (trimmed
                (let loop ((s pad))
                  (if (and (> (string-length s) 0)
                           (char=? (string-ref s (- (string-length s) 1)) #\0))
                      (loop (substring s 0 (- (string-length s) 1)))
                      s))))
          (if (< (string-length trimmed) 2)
              (string-append whole-str "." trimmed
                             (if (= (string-length trimmed) 1) "0" ""))
              (string-append whole-str "." trimmed))))))

(define (pico-display p)
  (string-append "$" (pico-to-decimal-string p)))

(define (pico-to-json p)
  (if (<= p u64-max)
      (jnum (number->string p))
      (jstr (number->string p))))

(define (pico-from-json v)
  ;; Matches PicoUsd's serde Deserialize implementation.
  (cond
    ((jnum? v)
     (let* ((raw (jnum-raw v))
            (n (parse-int-string raw)))
       (cond
         ((not n)
          (cons 'err (string-append "invalid pico-dollar number: " raw)))
         ((< n 0)
          (cons 'err (string-append "negative USD amount rejected: "
                                    (number->string n) " picos")))
         ((> n u64-max)
          (cons 'err (string-append "pico-dollar number exceeds u64: " raw)))
         (else (cons 'ok n)))))
    ((jstr? v)
     (let* ((t (str-trim v))
            (n (parse-int-string t)))
       (if (not n)
           (cons 'err (string-append "invalid pico integer string: \"" v "\""))
           (pico-from-picos n))))
    (else (cons 'err "expected a non-negative integer pico-dollar count"))))

(define (pico-from-json-value v ceil-round)
  (cond
    ((jnum? v) (parse-decimal-str (jnum-raw v) ceil-round))
    ((jstr? v) (parse-decimal-str v ceil-round))
    (else (cons 'err "expected numeric or decimal-string USD"))))

;;; --- BillingOutcome ------------------------------------------------------

(define (bo-verified-zero reason) (list 'verified-zero reason))
(define (bo-not-metered) 'not-metered)
(define (bo-settled picos) (list 'settled picos))
(define (bo-unknown reason reported) (list 'unknown reason reported))

(define (bo? v)
  (or (eq? v 'not-metered)
      (and (pair? v)
           (memq (car v) '(verified-zero settled unknown)))))

(define (bo-kind v)
  (if (eq? v 'not-metered) 'not-metered (car v)))

(define (bo-reason v)
  (if (pair? v) (cadr v) #f))

(define (bo-picos v)
  (if (and (pair? v) (eq? (car v) 'settled)) (cadr v) #f))

(define (bo-reported v)
  (cond
    ((eq? v 'not-metered) #f)
    ((eq? (car v) 'verified-zero) 0)
    ((eq? (car v) 'settled) (cadr v))
    ((eq? (car v) 'unknown) (caddr v))
    (else #f)))

(define (bo-parse v)
  (if (not (jobj? v))
      (cons 'err "billing outcome is not an object")
      (let ((status (jget v "status")))
        (cond
          ((not (string? status))
           (cons 'err "missing field `status`"))
          ((string=? status "verified_zero")
           (let ((reason (jget v "reason")))
             (if (string? reason)
                 (cons 'ok (bo-verified-zero reason))
                 (cons 'err "missing field `reason`"))))
          ((string=? status "not_metered")
           (cons 'ok (bo-not-metered)))
          ((string=? status "settled")
           (if (not (jhas? v "cost_picos"))
               (cons 'err "missing field `cost_picos`")
               (let ((pr (pico-from-json (jget v "cost_picos"))))
                 (if (eq? (car pr) 'err)
                     pr
                     (cons 'ok (bo-settled (cdr pr)))))))
          ((string=? status "unknown")
           (let ((reason (jget v "reason")))
             (if (not (string? reason))
                 (cons 'err "missing field `reason`")
                 (let ((reported
                        (if (and (jhas? v "reported_cost_picos")
                                 (not (jnull? (jget v "reported_cost_picos"))))
                            (let ((pr (pico-from-json (jget v "reported_cost_picos"))))
                              (if (eq? (car pr) 'err) pr (cons 'ok (cdr pr))))
                            (cons 'ok #f))))
                   (if (eq? (car reported) 'err)
                       reported
                       (cons 'ok (bo-unknown reason (cdr reported))))))))
          (else (cons 'err (string-append "unknown billing status: " status)))))))

;;; --- Sum -----------------------------------------------------------------

(define-record-type sum
  (fields settled unknown plan))

(define (sum-default)
  (make-sum #f 0 0))

(define-record-type token-usage
  (fields tokens-in tokens-cached tokens-out ms))

(define-record-type call
  (fields day model through billing on-a-plan usage by-subagent search))

(define (sum-add sum call)
  ;; Returns (cons 'ok new-sum) or (cons 'err message).
  (let ((billing (call-billing call)))
    (cond
      ((and billing (eq? (bo-kind billing) 'settled))
       (let ((known (bo-picos billing))
             (settled (or (sum-settled sum) 0)))
         (let ((r (pico-checked-add settled known)))
           (if (eq? (car r) 'err)
               r
               (cons 'ok (make-sum (cdr r)
                                   (sum-unknown sum)
                                   (sum-plan sum)))))))
      ((and billing (eq? (bo-kind billing) 'verified-zero))
       (let ((settled (or (sum-settled sum) 0)))
         (let ((r (pico-checked-add settled 0)))
           (if (eq? (car r) 'err)
               r
               (cons 'ok (make-sum (cdr r)
                                   (sum-unknown sum)
                                   (sum-plan sum)))))))
      ((and billing (eq? (bo-kind billing) 'not-metered))
       (cons 'ok (make-sum (sum-settled sum)
                           (sum-unknown sum)
                           (+ (sum-plan sum) 1))))
      ((not billing)
       (if (call-on-a-plan call)
           (cons 'ok (make-sum (sum-settled sum)
                               (sum-unknown sum)
                               (+ (sum-plan sum) 1)))
           (cons 'ok (make-sum (sum-settled sum)
                               (+ (sum-unknown sum) 1)
                               (sum-plan sum)))))
      (else
       (cons 'ok (make-sum (sum-settled sum)
                           (+ (sum-unknown sum) 1)
                           (sum-plan sum)))))))

(define (sum-fields-json sum)
  ;; Rust json! sorts keys; json-write-canonical does the same.
  (jobj (list (cons "settled" (if (sum-settled sum)
                                  (pico-display (sum-settled sum))
                                  'null))
              (cons "unknown" (jnum (number->string (sum-unknown sum))))
              (cons "plan" (jnum (number->string (sum-plan sum)))))))

(define (sum-cells sum)
  (list (if (sum-settled sum) (pico-display (sum-settled sum)) "-")
        (if (= (sum-unknown sum) 0) "-" (number->string (sum-unknown sum)))
        (if (= (sum-plan sum) 0) "-" (number->string (sum-plan sum)))))

;;; --- Stop configuration and thresholds -----------------------------------

(define default-warn-usd "1.00")
(define default-stop-usd "5.00")

(define (stop-amounts warn-str stop-str)
  ;; Returns (cons 'ok (cons warn stop)) or (cons 'err message).
  (let ((w (parse-decimal-str warn-str #f))
        (s (parse-decimal-str stop-str #f)))
    (cond
      ((eq? (car w) 'err) w)
      ((eq? (car s) 'err) s)
      ((or (= (cdr s) 0) (> (cdr w) (cdr s)))
       (cons 'err "stop.stop_usd must be positive and at least as high as stop.warn_usd"))
      (else (cons 'ok (cons (cdr w) (cdr s)))))))
