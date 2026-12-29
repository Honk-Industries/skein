(import (chezscheme))
;; Test-only helper: convert a HJNL2 journal into a SKIPC1 stream.
(include "util.scm")
(include "ipc.scm")

(define (read-bytes path)
  (let ((p (open-file-input-port path (file-options) (buffer-mode block) #f)))
    (let ((bv (get-bytevector-all p)))
      (close-port p)
      bv)))

(define (bv-slice bv start end)
  (let ((out (make-bytevector (- end start))))
    (do ((i start (+ i 1)) (j 0 (+ j 1)))
        ((= i end) out)
      (bytevector-u8-set! out j (bytevector-u8-ref bv i)))))

(define (bytes-utf8 bv start end)
  (utf8-decode (bv-slice bv start end)))

(define (find-newline bv start)
  (let ((n (bytevector-length bv)))
    (let loop ((i start))
      (cond ((>= i n) #f)
            ((= (bytevector-u8-ref bv i) 10) i)
            (else (loop (+ i 1)))))))

(define (find-byte bv start b)
  (let ((n (bytevector-length bv)))
    (let loop ((i start))
      (cond ((>= i n) #f)
            ((= (bytevector-u8-ref bv i) b) i)
            (else (loop (+ i 1)))))))

(define (valid-hex64? s)
  (and (= (string-length s) 64)
       (let loop ((i 0))
         (or (= i 64)
             (and (>= (lower-hex-digit (string-ref s i)) 0)
                  (loop (+ i 1)))))))

(define (blob-ref? v)
  (and (jobj? v)
       (= (length (jobj-fields v)) 2)
       (string? (jget v "blob"))
       (j-u64-value (jget v "len"))))

(define (journal->ipc journal-path thread-dir)
  (let* ((bv (read-bytes journal-path))
         (size (bytevector-length bv))
         (zero-sha "0000000000000000000000000000000000000000000000000000000000000000"))
    (let loop ((pos 0) (expected-seq 1) (prev-sha zero-sha) (frames '()))
      (if (= pos size)
          (append (reverse frames)
                  (list (format "T clean ~a" size) "Z"))
          (let* ((nl (find-newline bv pos))
                 (bad-header
                  (lambda ()
                    (append (reverse frames)
                            (list (format "T corrupt ~a ~a"
                                          pos
                                          (hex-encode-string
                                           (format "bad header at seq ~a, offset ~a"
                                                   expected-seq pos)))
                                  "Z")))))
            (if (not nl)
                (append (reverse frames)
                        (list (format "T corrupt ~a ~a"
                                      pos
                                      (hex-encode-string
                                       (format "bad header at seq ~a, offset ~a"
                                               expected-seq pos)))
                              "Z"))
                (let* ((header (bytes-utf8 bv pos nl))
                       (tokens (map (lambda (s) s)
                                    (let loop ((i 0) (start 0) (acc '()))
                                      (cond
                                        ((= i (string-length header))
                                         (reverse (cons (substring header start i) acc)))
                                        ((char=? (string-ref header i) #\space)
                                         (loop (+ i 1) (+ i 1)
                                               (cons (substring header start i) acc)))
                                        (else (loop (+ i 1) start acc)))))))
                  (if (or (not (= (length tokens) 5))
                          (not (string=? (car tokens) "HJNL2"))
                          (not (parse-uint-string (cadr tokens)))
                          (not (parse-uint-string (caddr tokens)))
                          (not (valid-hex64? (cadddr tokens)))
                          (not (valid-hex64? (list-ref tokens 4))))
                      (bad-header)
                      (let* ((seq (parse-uint-string (cadr tokens)))
                             (len (parse-uint-string (caddr tokens)))
                             (sha (list-ref tokens 4))
                             (payload-start (+ nl 1))
                             (payload-end (+ payload-start len)))
                        (cond
                          ((> payload-end size)
                           (append (reverse frames)
                                   (list (format "T torn ~a ~a"
                                                 pos
                                                 (hex-encode-string
                                                  (format "incomplete record at seq ~a, offset ~a"
                                                          seq pos)))
                                         "Z")))
                          ((or (not (string=? (cadddr tokens) prev-sha))
                               (not (= seq expected-seq)))
                           (append (reverse frames)
                                   (list (format "T corrupt ~a ~a"
                                                 pos
                                                 (hex-encode-string
                                                  (format "hash chain mismatch at seq ~a, offset ~a"
                                                          seq pos)))
                                         "Z")))
                          (else
                           (let* ((payload-bytes (bv-slice bv payload-start payload-end))
                                  (payload-text (utf8-decode payload-bytes)))
                             (if (not payload-text)
                                 (append (reverse frames)
                                         (list (format "T corrupt ~a ~a" pos
                                                       (hex-encode-string
                                                        (format "bad payload at seq ~a, offset ~a"
                                                                seq pos)))
                                               "Z"))
                                 (let ((parsed (json-parse payload-text)))
                                   (if (not (eq? (car parsed) 'ok))
                                       (append (reverse frames)
                                               (list (format "T corrupt ~a ~a" pos
                                                             (hex-encode-string
                                                              (format "bad payload at seq ~a, offset ~a"
                                                                      seq pos)))
                                                     "Z"))
                                       (let* ((v (cdr parsed))
                                              (resolved
                                               (if (blob-ref? v)
                                                   (let* ((blob-name (jget v "blob"))
                                                          (blob-len (j-u64-value (jget v "len")))
                                                          (blob-path
                                                           (string-append thread-dir "/blobs/" blob-name)))
                                                     (guard (e (#t #f))
                                                       (let* ((bb (read-bytes blob-path)))
                                                         (if (= (bytevector-length bb) blob-len)
                                                             (let ((bt (utf8-decode bb)))
                                                               (if bt
                                                                   (let ((bp (json-parse bt)))
                                                                     (if (eq? (car bp) 'ok)
                                                                         (cdr bp)
                                                                         #f))
                                                                   #f))
                                                             #f))))
                                                   v)))
                                         (if (not resolved)
                                             (append (reverse frames)
                                                     (list (format "T corrupt ~a ~a" pos
                                                                   (hex-encode-string
                                                                    (format "bad blob at seq ~a, offset ~a"
                                                                            seq pos)))
                                                           "Z"))
                                             (let* ((at-v (jget resolved "at"))
                                                    (at (j-u64-value at-v))
                                                    (at-s (if at (number->string at) "-"))
                                                    (line (string-append
                                                           "F " (number->string seq) " "
                                                           at-s " " sha " "
                                                           (ipc-write-value resolved)))
                                                    (after-payload payload-end))
                                               (let ((end-nl (if (and (< after-payload size)
                                                                     (= (bytevector-u8-ref bv after-payload) 10))
                                                                 (find-newline bv (+ after-payload 1))
                                                                 #f)))
                                                 (if (not end-nl)
                                                     (append (reverse frames)
                                                             (list (format "T torn ~a ~a"
                                                                           pos
                                                                           (hex-encode-string
                                                                            (format "incomplete record at seq ~a, offset ~a"
                                                                                    seq pos)))
                                                                   "Z"))
                                                     (let* ((end-line (bytes-utf8 bv (+ after-payload 1) end-nl))
                                                            (next (+ end-nl 1)))
                                                       (if (not (string=? end-line (string-append "END " sha)))
                                                           (append (reverse frames)
                                                                   (list (format "T corrupt ~a ~a"
                                                                                 pos
                                                                                 (hex-encode-string
                                                                                  (format "bad end marker at seq ~a, offset ~a"
                                                                                          seq pos)))
                                                                         "Z"))
                                                           (loop next (+ seq 1) sha
                                                                 (cons line frames))))))))))))))))))))))))

(define (main)
  (let ((args (cdr (command-line))))
    (if (not (or (= (length args) 1) (= (length args) 2)))
        (begin (display "usage: journal2ipc.scm JOURNAL [THREAD-DIR]\n" (current-error-port))
               (exit 2))
        (let* ((journal (car args))
               (dir (if (= (length args) 2)
                        (cadr args)
                        (let ((i (str-find journal "/" 0)))
                          (let loop ((j (string-length journal)))
                            (cond ((= j 0) ".")
                                  ((char=? (string-ref journal (- j 1)) #\/)
                                   (substring journal 0 (- j 1)))
                                  (else (loop (- j 1)))))))))
          (guard (e (#t
                     (let* ((msg (if (and (pair? e) (string? (cdr e)))
                                     (cdr e)
                                     (call-with-string-output-port
                                      (lambda (p) (display-condition e p)))))
                            (line (string-append "X " (hex-encode-string msg))))
                       (write-string-to-stdout (string-append line "\n"))
                       (exit 1))))
            (let ((lines (journal->ipc journal dir)))
              (write-string-to-stdout
               (string-append (str-join (cons "SKIPC1" lines) "\n") "\n"))))))))

(main)
