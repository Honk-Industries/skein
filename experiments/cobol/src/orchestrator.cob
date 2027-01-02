       IDENTIFICATION DIVISION.
       PROGRAM-ID. ORCHESTRATOR.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 OR-MAX PIC S9(9) COMP-5 VALUE 8.
       01 OR-POOL-CAP PIC S9(9) COMP-5 VALUE 4194304.
       01 OR-POOL PIC X(4194304).
       01 OR-POOL-USED PIC S9(9) COMP-5.
       01 OR-RAW PIC X(1048576).
       01 OR-RAWMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-RAWLEN PIC S9(9) COMP-5.
       01 OR-IN PIC X(4194304).
       01 OR-INLEN PIC S9(9) COMP-5.
       01 OR-INMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 OR-STR PIC X(1048576).
       01 OR-STRMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-STRLEN PIC S9(9) COMP-5.
       01 OR-WORKER PIC X(1024).
       01 OR-WORKERLEN PIC S9(9) COMP-5.
       01 OR-MAXCONC PIC S9(9) COMP-5.
       01 OR-BATCH-LIMIT PIC S9(9) COMP-5.
       01 OR-JOB-COUNT PIC S9(9) COMP-5.
       01 OR-JOBS.
          05 OR-JB OCCURS 8.
             10 OR-J-POOL-OFF PIC S9(9) COMP-5.
             10 OR-J-POOL-LEN PIC S9(9) COMP-5.
             10 OR-J-NAME PIC X(256).
             10 OR-J-NAMELEN PIC S9(9) COMP-5.
             10 OR-J-ROLE PIC X(256).
             10 OR-J-ROLELEN PIC S9(9) COMP-5.
             10 OR-J-DIR PIC X(4096).
             10 OR-J-DIRLEN PIC S9(9) COMP-5.
             10 OR-J-SECONDS PIC S9(18) COMP-5.
             10 OR-J-MAXCONC PIC S9(9) COMP-5.
             10 OR-J-CHANGES PIC S9(4) COMP-5.
             10 OR-J-BEFORE PIC S9(9) COMP-5.
             10 OR-J-STATE PIC S9(4) COMP-5.
             10 OR-J-PID PIC S9(9) COMP-5.
             10 OR-J-IN-FD PIC S9(9) COMP-5.
             10 OR-J-OUT-FD PIC S9(9) COMP-5.
             10 OR-J-ERR-FD PIC S9(9) COMP-5.
             10 OR-J-IN-WRITTEN PIC S9(9) COMP-5.
             10 OR-J-BEGAN PIC S9(18) COMP-5.
             10 OR-J-BEGAN-PRESENT PIC S9(4) COMP-5.
             10 OR-J-DURATION PIC S9(18) COMP-5.
             10 OR-J-DUR-PRESENT PIC S9(4) COMP-5.
             10 OR-J-CODE PIC S9(9) COMP-5.
             10 OR-J-STARTED PIC S9(4) COMP-5.
             10 OR-J-START-ERR PIC X(256).
             10 OR-J-START-ERRLEN PIC S9(9) COMP-5.
             10 OR-J-ERR-BUF PIC X(4096).
             10 OR-J-ERR-LEN PIC S9(9) COMP-5.
             10 OR-J-OUT-BUF PIC X(65536).
             10 OR-J-OUT-LEN PIC S9(9) COMP-5.
       01 OR-NODE PIC S9(9) COMP-5.
       01 OR-ROOT PIC S9(9) COMP-5.
       01 OR-CHILD PIC S9(9) COMP-5.
       01 OR-JOBS-NODE PIC S9(9) COMP-5.
       01 OR-KEY PIC X(256).
       01 OR-KEYLEN PIC S9(9) COMP-5.
       01 OR-VAL PIC S9(18) COMP-5.
       01 OR-OK PIC S9(9) COMP-5.
       01 OR-TYPE PIC S9(9) COMP-5.
       01 OR-JERR PIC X(32).
       01 OR-JERRPOS PIC S9(9) COMP-5.
       01 OR-ERRBUF PIC X(512).
       01 OR-TAILCODE PIC S9(4) COMP-5.
       01 OR-TAILOFF PIC S9(18) COMP-5.
       01 OR-TAILDET PIC X(512).
       01 OR-I PIC S9(9) COMP-5.
       01 OR-JIDX PIC S9(9) COMP-5.
       01 OR-K PIC S9(9) COMP-5.
       01 OR-ARRAY-CNT PIC S9(9) COMP-5.
       01 OR-ARRAY-IDX PIC S9(9) COMP-5.
       01 OR-ARRAY-ITEM PIC S9(9) COMP-5.
       01 OR-FAIL PIC S9(4) COMP-5.
       01 OR-FAILMSG PIC X(512).
       01 OR-ARGV PIC X(2048).
       01 OR-ARGVLEN PIC S9(9) COMP-5.
       01 OR-ENV PIC X(256).
       01 OR-ENVLEN PIC S9(9) COMP-5.
       01 OR-CWD PIC X(16).
       01 OR-CWDLEN PIC S9(9) COMP-5.
       01 OR-PIPE-G.
          05 OR-PIPE-FD PIC S9(9) COMP-5 OCCURS 2.
       01 OR-CHILD-IN PIC S9(9) COMP-5.
       01 OR-CHILD-OUT PIC S9(9) COMP-5.
       01 OR-CHILD-ERR PIC S9(9) COMP-5.
       01 OR-NEWPG PIC S9(9) COMP-5 VALUE 0.
       01 OR-PID PIC S9(9) COMP-5.
       01 OR-RC PIC S9(9) COMP-5.
       01 OR-NOW PIC S9(18) COMP-5.
       01 OR-BEGAN PIC S9(18) COMP-5.
       01 OR-WAIT-LIMIT PIC S9(18) COMP-5.
       01 OR-ASKED PIC S9(4) COMP-5.
       01 OR-ASKED-AT PIC S9(18) COMP-5.
       01 OR-CANCELLED PIC S9(4) COMP-5.
       01 OR-CANCEL-NOW PIC S9(4) COMP-5.
       01 OR-WAKE-G.
          05 OR-WAKE-PIPE PIC S9(9) COMP-5 OCCURS 2.
       01 OR-WAKE-RD PIC S9(9) COMP-5.
       01 OR-WAKE-WR PIC S9(9) COMP-5.
       01 OR-POLL-FDS-G.
          05 OR-POLL-FDS PIC S9(9) COMP-5 OCCURS 32.
       01 OR-POLL-EVENTS-G.
          05 OR-POLL-EVENTS PIC S9(9) COMP-5 OCCURS 32.
       01 OR-POLL-REVS-G.
          05 OR-POLL-REVS PIC S9(9) COMP-5 OCCURS 32.
       01 OR-POLL-JOB PIC S9(9) COMP-5 OCCURS 32.
       01 OR-POLL-KIND PIC S9(4) COMP-5 OCCURS 32.
       01 OR-POLL-N PIC S9(9) COMP-5.
       01 OR-POLL-TIMEOUT PIC S9(9) COMP-5.
       01 OR-POLL-RC PIC S9(9) COMP-5.
       01 OR-POLL-IDX PIC S9(9) COMP-5.
       01 OR-READ-BUF PIC X(8192).
       01 OR-READ-LEN PIC S9(9) COMP-5.
       01 OR-READ-RC PIC S9(9) COMP-5.
       01 OR-WRITE-LEN PIC S9(9) COMP-5.
       01 OR-WRITE-RC PIC S9(9) COMP-5.
       01 OR-WAIT-PID PIC S9(9) COMP-5.
       01 OR-WAIT-OPT PIC S9(9) COMP-5 VALUE 1.
       01 OR-WAIT-STATUS PIC S9(9) COMP-5.
       01 OR-WAIT-RC PIC S9(9) COMP-5.
       01 OR-EXIT-CODE PIC S9(9) COMP-5.
       01 OR-DONE-FLAG PIC S9(4) COMP-5.
       01 OR-SKIP-POLL PIC S9(4) COMP-5.
       01 OR-NEWLY-FINISHED PIC S9(4) COMP-5.
       01 OR-HAS-QUEUED PIC S9(4) COMP-5.
       01 OR-ALL-DONE PIC S9(4) COMP-5.
       01 OR-ACTIVE-TOTAL PIC S9(9) COMP-5.
       01 OR-ACTIVE-ROLE PIC S9(9) COMP-5.
       01 OR-ROLE-CAP PIC S9(9) COMP-5.
       01 OR-LAUNCH-BREAK PIC S9(4) COMP-5.
       01 OR-ELAPSED PIC S9(18) COMP-5.
       01 OR-REMAIN PIC S9(18) COMP-5.
       01 OR-REM-MS PIC S9(9) COMP-5.
       01 OR-JOB-DONE PIC S9(4) COMP-5.
       01 OR-RENEWING PIC S9(4) COMP-5.
       01 OR-CONTENT PIC X(1048576).
       01 OR-CONTENTLEN PIC S9(9) COMP-5.
       01 OR-CONTENTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-ESC PIC X(1048576).
       01 OR-ESCLEN PIC S9(9) COMP-5.
       01 OR-ESCMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-OUT PIC X(1048576).
       01 OR-OUTLEN PIC S9(9) COMP-5.
       01 OR-OUTMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-ARGSLEN PIC S9(9) COMP-5.
       01 OR-CMDLINE PIC X(4096).
       01 OR-J-TMPFD PIC S9(9) COMP-5.
       01 OR-SIG PIC S9(9) COMP-5.
       01 OR-READ-LOOP-FLAG PIC S9(4) COMP-5.
       01 OR-WRITE-LOOP-FLAG PIC S9(4) COMP-5.
       01 OR-STARTED-PRESENT PIC S9(4) COMP-5.
       01 OR-FMT-VAL PIC 9(18) COMP-5.
       01 OR-FMT-D PIC Z(17)9.
       01 OR-FMT-X PIC X(18).
       01 OR-FMT-X2 PIC X(18).
       01 OR-APPEND-LEN PIC S9(9) COMP-5.
       01 OR-REQ-TOTAL PIC S9(9) COMP-5.
       01 OR-SRCH-TOTAL PIC S9(9) COMP-5.
       01 OR-RAN-FLAG PIC S9(4) COMP-5.
       01 OR-FINISHED-FLAG PIC S9(4) COMP-5.
       01 OR-STATE-STR PIC X(64).
       01 OR-STATE-LEN PIC S9(9) COMP-5.
       01 OR-ERR-STR PIC X(512).
       01 OR-ERR-STRLEN PIC S9(9) COMP-5.
       01 OR-HAS-ERR PIC S9(4) COMP-5.
       01 OR-RESMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 OR-SAID-RAW PIC X(4096).
       01 OR-SAID-RAWLEN PIC S9(9) COMP-5.
       01 OR-ISSTDERR PIC S9(4) COMP-5.
       01 OR-RES-ERR PIC X(512).
       01 OR-RES-OUT PIC X(1048576).
       01 OR-RES-OUTLEN PIC S9(9) COMP-5.
       01 OR-CALL-DIR PIC X(4096).
       01 OR-CALL-DIRLEN PIC S9(9) COMP-5.
       01 OR-CALL-BEFORE PIC S9(9) COMP-5.
       01 OR-CALL-NAME PIC X(256).
       01 OR-CALL-NAMELEN PIC S9(9) COMP-5.
       01 OR-CALL-ROLE PIC X(256).
       01 OR-CALL-ROLELEN PIC S9(9) COMP-5.
       01 OR-CALL-DUR PIC S9(18) COMP-5.
       01 OR-CALL-DURP PIC S9(4) COMP-5.
       01 OR-USE-RAW PIC X(4096).
       01 OR-USE-RAWLEN PIC S9(9) COMP-5.
       01 OR-START-MSG PIC X(256).
       01 OR-JOBRES-NODE PIC S9(9) COMP-5.
       01 OR-STATE-NODE PIC S9(9) COMP-5.
       01 OR-REQ-NODE PIC S9(9) COMP-5.
       01 OR-SRCH-NODE PIC S9(9) COMP-5.
       01 OR-TERM-FOUND PIC S9(4) COMP-5.
       01 OR-RENEW-KIND PIC S9(4) COMP-5.
       01 OR-RENEW-CNT PIC S9(9) COMP-5.
       01 OR-RENEW-NODE PIC S9(9) COMP-5.
       01 OR-RENEW-EFFECT PIC X(64).
       01 OR-RENEW-EFFECTLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT OR-CMDLINE FROM COMMAND-LINE
           MOVE 0 TO OR-ARGSLEN
           PERFORM VARYING OR-I FROM 4096 BY -1 UNTIL OR-I < 1 OR
              OR-CMDLINE(OR-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE OR-I TO OR-ARGSLEN
           MOVE SPACES TO OR-FAILMSG
           MOVE 0 TO OR-FAIL
           MOVE 0 TO OR-POOL-USED
           MOVE 0 TO OR-JOB-COUNT
           PERFORM OR-READ-CONFIG
           IF OR-FAIL = 1
              DISPLAY "ERROR " FUNCTION TRIM(OR-FAILMSG)
              MOVE 1 TO RETURN-CODE
              STOP RUN
           END-IF
           PERFORM OR-INIT-JOBS
           IF OR-FAIL = 1
              DISPLAY "ERROR " FUNCTION TRIM(OR-FAILMSG)
              MOVE 1 TO RETURN-CODE
              STOP RUN
           END-IF
           PERFORM OR-INIT-SIGNALS
           CALL "sp_now_ms" USING OR-BEGAN
           PERFORM OR-MAIN-LOOP
           IF OR-FAIL = 1
              DISPLAY "ERROR " FUNCTION TRIM(OR-FAILMSG)
              MOVE 1 TO RETURN-CODE
              STOP RUN
           END-IF
           PERFORM OR-COLLECT-RESULTS
           PERFORM OR-EMIT
           STOP RUN.

       OR-READ-CONFIG.
           MOVE SPACES TO OR-ARGV
           MOVE SPACES TO OR-WORKER
           MOVE 0 TO OR-WORKERLEN
           MOVE 8 TO OR-MAXCONC
           MOVE 0 TO OR-JOB-COUNT
           CALL "sp_read_file" USING OR-CMDLINE OR-ARGSLEN OR-IN
             OR-INMAX OR-INLEN RETURNING OR-RC
           IF OR-RC NOT = 0
              MOVE "cannot read configuration file" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-PARSE" USING OR-IN OR-INLEN OR-ROOT OR-JERR
             OR-JERRPOS
           IF OR-ROOT = 0
              STRING "invalid configuration JSON: "
                FUNCTION TRIM(OR-JERR)
                DELIMITED BY SIZE INTO OR-FAILMSG
              END-STRING
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-ROOT TO OR-NODE
           MOVE "max_concurrency" TO OR-KEY
           MOVE 15 TO OR-KEYLEN
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD > 0
              CALL "JSON-GET-INT" USING OR-CHILD OR-VAL OR-OK
              IF OR-OK = 1 AND OR-VAL > 0
                 MOVE OR-VAL TO OR-MAXCONC
              END-IF
           END-IF
           MOVE "worker" TO OR-KEY
           MOVE 6 TO OR-KEYLEN
           PERFORM OR-GET-STR-KEY
           IF OR-CHILD = 0 OR OR-STRLEN < 1 OR OR-STRLEN > 1024
              MOVE "configuration requires worker path" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-STR(1:OR-STRLEN) TO OR-WORKER(1:OR-STRLEN)
           MOVE OR-STRLEN TO OR-WORKERLEN
           MOVE "jobs" TO OR-KEY
           MOVE 4 TO OR-KEYLEN
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD = 0
              MOVE "configuration requires jobs array" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-CHILD TO OR-JOBS-NODE
           CALL "JSON-ARRAY-COUNT" USING OR-JOBS-NODE OR-ARRAY-CNT
           IF OR-ARRAY-CNT < 1 OR OR-ARRAY-CNT > OR-MAX
              MOVE "configuration requires between 1 and 8 jobs"
                TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-ARRAY-CNT TO OR-JOB-COUNT
           PERFORM VARYING OR-ARRAY-IDX FROM 1 BY 1
              UNTIL OR-ARRAY-IDX > OR-ARRAY-CNT
              CALL "JSON-ARRAY-AT" USING OR-JOBS-NODE OR-ARRAY-IDX
                OR-ARRAY-ITEM
              MOVE OR-ARRAY-ITEM TO OR-NODE
              PERFORM OR-PARSE-JOB
              IF OR-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
      * SUB-02: a writable subagent must be dispatched alone.
           IF OR-JOB-COUNT > 1
              PERFORM VARYING OR-I FROM 1 BY 1
                 UNTIL OR-I > OR-JOB-COUNT
                 IF OR-J-CHANGES(OR-I) = 1
                    MOVE SPACES TO OR-FAILMSG
                    STRING 'a writable subagent ("changes": true) '
                      'must be dispatched alone'
                      DELIMITED BY SIZE INTO OR-FAILMSG
                    END-STRING
                    MOVE 1 TO OR-FAIL
                    EXIT PERFORM
                 END-IF
              END-PERFORM
           END-IF
           EXIT.

       OR-PARSE-JOB.
           MOVE OR-ARRAY-IDX TO OR-JIDX
           CALL "JSON-RAW" USING OR-NODE OR-RAW OR-RAWMAX OR-RAWLEN
             OR-JERR
           IF OR-RAWLEN < 1 OR OR-RAWLEN > OR-RAWMAX
              MOVE "job JSON too large" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           IF OR-POOL-USED + OR-RAWLEN > OR-POOL-CAP
              MOVE "resource_limit: job_pool" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           COMPUTE OR-J-POOL-OFF(OR-JIDX) = OR-POOL-USED + 1
           MOVE OR-RAWLEN TO OR-J-POOL-LEN(OR-JIDX)
           MOVE OR-RAW(1:OR-RAWLEN)
             TO OR-POOL(OR-J-POOL-OFF(OR-JIDX):OR-RAWLEN)
           ADD OR-RAWLEN TO OR-POOL-USED
           MOVE "name" TO OR-KEY MOVE 4 TO OR-KEYLEN
           PERFORM OR-GET-STR-KEY
           IF OR-CHILD = 0 OR OR-STRLEN < 1 OR OR-STRLEN > 256
              MOVE "job requires name" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-STR(1:OR-STRLEN) TO OR-J-NAME(OR-JIDX)
           MOVE OR-STRLEN TO OR-J-NAMELEN(OR-JIDX)
           MOVE "role" TO OR-KEY MOVE 4 TO OR-KEYLEN
           PERFORM OR-GET-STR-KEY
           IF OR-CHILD = 0 OR OR-STRLEN < 1 OR OR-STRLEN > 256
              MOVE "job requires role" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-STR(1:OR-STRLEN) TO OR-J-ROLE(OR-JIDX)
           MOVE OR-STRLEN TO OR-J-ROLELEN(OR-JIDX)
           MOVE "lead" TO OR-KEY MOVE 4 TO OR-KEYLEN
           PERFORM OR-GET-STR-KEY
           IF OR-CHILD = 0 OR OR-STRLEN < 1 OR OR-STRLEN > 4096
              MOVE "job requires lead" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-STR(1:OR-STRLEN) TO OR-RAW(1:OR-STRLEN)
           COMPUTE OR-K = OR-STRLEN + 1
           MOVE "/helpers/" TO OR-RAW(OR-K:9)
           ADD 9 TO OR-K
           MOVE OR-J-NAME(OR-JIDX)(1:OR-J-NAMELEN(OR-JIDX))
             TO OR-RAW(OR-K:OR-J-NAMELEN(OR-JIDX))
           COMPUTE OR-J-DIRLEN(OR-JIDX) =
              OR-K + OR-J-NAMELEN(OR-JIDX) - 1
           IF OR-J-DIRLEN(OR-JIDX) > 4096
              MOVE "job directory path too long" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-RAW(1:OR-J-DIRLEN(OR-JIDX))
             TO OR-J-DIR(OR-JIDX)
           MOVE "seconds" TO OR-KEY MOVE 7 TO OR-KEYLEN
           PERFORM OR-GET-INT-KEY
           IF OR-CHILD > 0 AND OR-OK = 1 AND OR-VAL >= 0
              MOVE OR-VAL TO OR-J-SECONDS(OR-JIDX)
           ELSE
              MOVE 60 TO OR-J-SECONDS(OR-JIDX)
           END-IF
           MOVE -1 TO OR-J-MAXCONC(OR-JIDX)
           MOVE "max_concurrency" TO OR-KEY MOVE 15 TO OR-KEYLEN
           PERFORM OR-GET-INT-KEY
           IF OR-CHILD > 0 AND OR-OK = 1 AND OR-VAL >= 0
              MOVE OR-VAL TO OR-J-MAXCONC(OR-JIDX)
           END-IF
           MOVE 0 TO OR-J-CHANGES(OR-JIDX)
           MOVE "changes" TO OR-KEY MOVE 7 TO OR-KEYLEN
           PERFORM OR-GET-BOOL-KEY
           IF OR-CHILD > 0 AND OR-OK = 1 AND OR-VAL = 1
              MOVE 1 TO OR-J-CHANGES(OR-JIDX)
           END-IF
           MOVE 0 TO OR-J-STATE(OR-JIDX)
           MOVE -1 TO OR-J-IN-FD(OR-JIDX) OR-J-OUT-FD(OR-JIDX)
           MOVE -1 TO OR-J-ERR-FD(OR-JIDX)
           MOVE 0 TO OR-J-IN-WRITTEN(OR-JIDX)
           MOVE 0 TO OR-J-CODE(OR-JIDX)
           MOVE 0 TO OR-J-STARTED(OR-JIDX)
           MOVE 0 TO OR-J-BEGAN-PRESENT(OR-JIDX)
           MOVE 0 TO OR-J-DUR-PRESENT(OR-JIDX)
           MOVE 0 TO OR-J-ERR-LEN(OR-JIDX)
           MOVE 0 TO OR-J-OUT-LEN(OR-JIDX)
           MOVE 0 TO OR-J-START-ERRLEN(OR-JIDX)
           MOVE 0 TO OR-J-BEFORE(OR-JIDX)
           MOVE SPACES TO OR-J-START-ERR(OR-JIDX)
           EXIT.

       OR-INIT-JOBS.
           EVALUATE TRUE
              WHEN OR-MAXCONC < 1
                 MOVE 1 TO OR-BATCH-LIMIT
              WHEN OR-MAXCONC > 8
                 MOVE 8 TO OR-BATCH-LIMIT
              WHEN OTHER
                 MOVE OR-MAXCONC TO OR-BATCH-LIMIT
           END-EVALUATE
           MOVE 0 TO OR-WAIT-LIMIT
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-SECONDS(OR-I) > OR-WAIT-LIMIT
                 MOVE OR-J-SECONDS(OR-I) TO OR-WAIT-LIMIT
              END-IF
           END-PERFORM
           ADD 10 TO OR-WAIT-LIMIT
           MULTIPLY OR-WAIT-LIMIT BY 1000 GIVING OR-WAIT-LIMIT
      * Build argv/env/cwd for the worker.
           MOVE LOW-VALUES TO OR-ARGV
           MOVE OR-WORKER(1:OR-WORKERLEN) TO OR-ARGV(1:OR-WORKERLEN)
           MOVE "--subagent" TO OR-ARGV(OR-WORKERLEN + 2:10)
           COMPUTE OR-ARGVLEN = OR-WORKERLEN + 12
           MOVE LOW-VALUES TO OR-ENV
           MOVE "SKEIN_ERRORS=json" TO OR-ENV(1:17)
           MOVE 18 TO OR-ENVLEN
           MOVE LOW-VALUES TO OR-CWD
           MOVE "/" TO OR-CWD(1:1)
           MOVE 1 TO OR-CWDLEN
      * Count existing records before starting each subagent.
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              CALL "JOURNAL-READ" USING OR-J-DIR(OR-I)
                OR-J-DIRLEN(OR-I) OR-ERRBUF OR-TAILCODE
                OR-TAILOFF OR-TAILDET
              IF OR-ERRBUF = SPACES
                 CALL "JOURNAL-RECORD-COUNT" USING OR-J-BEFORE(OR-I)
              ELSE
                 MOVE 0 TO OR-J-BEFORE(OR-I)
              END-IF
           END-PERFORM
           EXIT.

       OR-INIT-SIGNALS.
           CALL "sp_pipe" USING OR-WAKE-G RETURNING OR-RC
           IF OR-RC NOT = 0
              MOVE "failed to create wake pipe" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-WAKE-PIPE(1) TO OR-WAKE-RD
           MOVE OR-WAKE-PIPE(2) TO OR-WAKE-WR
           MOVE 1 TO OR-OK
           CALL "sp_set_nonblock" USING OR-WAKE-RD OR-OK RETURNING OR-RC
           MOVE 1 TO OR-OK
           CALL "sp_set_nonblock" USING OR-WAKE-WR OR-OK RETURNING OR-RC
           CALL "sp_install_signals" USING OR-WAKE-WR RETURNING OR-RC
           IF OR-RC NOT = 0
              MOVE "failed to install signal handlers" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
           END-IF
           EXIT.

       OR-LOOKUP-KEY.
           CALL "JSON-FIND" USING OR-NODE OR-KEY OR-KEYLEN OR-CHILD
           EXIT.

       OR-GET-STR-KEY.
           MOVE SPACES TO OR-STR
           MOVE 0 TO OR-STRLEN
           MOVE SPACES TO OR-JERR
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-STRING" USING OR-CHILD OR-STR OR-STRMAX
             OR-STRLEN OR-JERR
           EXIT.

       OR-GET-INT-KEY.
           MOVE 0 TO OR-VAL
           MOVE 0 TO OR-OK
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING OR-CHILD OR-VAL OR-OK
           EXIT.

       OR-GET-BOOL-KEY.
           MOVE 0 TO OR-VAL
           MOVE 0 TO OR-OK
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-BOOL" USING OR-CHILD OR-VAL OR-OK
           EXIT.

       OR-MAIN-LOOP.
           MOVE 0 TO OR-DONE-FLAG OR-ASKED OR-CANCELLED
           MOVE 0 TO OR-ASKED-AT
           PERFORM UNTIL OR-DONE-FLAG = 1 OR OR-FAIL = 1
              MOVE 0 TO OR-SKIP-POLL
              CALL "sp_now_ms" USING OR-NOW
              CALL "sp_cancel_requested" USING OR-CANCEL-NOW
              IF OR-CANCEL-NOW = 1
                 MOVE 1 TO OR-CANCELLED
              END-IF
              IF OR-ASKED = 0 AND OR-CANCELLED = 0
                 COMPUTE OR-ELAPSED = OR-NOW - OR-BEGAN
                 IF OR-ELAPSED < OR-WAIT-LIMIT
                    PERFORM OR-LAUNCH
                 ELSE
                    PERFORM OR-REQUEST-STOP
                 END-IF
              END-IF
              IF OR-ASKED = 0 AND OR-CANCELLED = 1
                 PERFORM OR-REQUEST-STOP
              END-IF
              PERFORM OR-REAP
              PERFORM OR-CHECK-ALL-DONE
              IF OR-ALL-DONE = 1
                 MOVE 1 TO OR-DONE-FLAG
                 EXIT PERFORM
              END-IF
              PERFORM OR-CHECK-QUEUED
              IF OR-NEWLY-FINISHED = 1 AND OR-ASKED = 0 AND
                 OR-CANCELLED = 0 AND OR-HAS-QUEUED = 1
                 MOVE 1 TO OR-SKIP-POLL
              END-IF
              IF OR-ASKED = 1
                 PERFORM OR-ESCALATE
              END-IF
              IF OR-SKIP-POLL = 0
                 PERFORM OR-POLL-ONCE
              END-IF
           END-PERFORM
           EXIT.

       OR-LAUNCH.
           MOVE 0 TO OR-LAUNCH-BREAK
           PERFORM VARYING OR-I FROM 1 BY 1
              UNTIL OR-I > OR-JOB-COUNT OR OR-LAUNCH-BREAK = 1
              IF OR-J-STATE(OR-I) = 0
                 MOVE 0 TO OR-ACTIVE-TOTAL
                 PERFORM VARYING OR-K FROM 1 BY 1
                    UNTIL OR-K > OR-JOB-COUNT
                    IF OR-J-STATE(OR-K) = 1
                       ADD 1 TO OR-ACTIVE-TOTAL
                    END-IF
                 END-PERFORM
                 IF OR-ACTIVE-TOTAL >= OR-BATCH-LIMIT
                    MOVE 1 TO OR-LAUNCH-BREAK
                    EXIT PERFORM
                 END-IF
                 MOVE OR-BATCH-LIMIT TO OR-ROLE-CAP
                 IF OR-J-MAXCONC(OR-I) >= 0
                    EVALUATE TRUE
                       WHEN OR-J-MAXCONC(OR-I) < 1
                          MOVE 1 TO OR-ROLE-CAP
                       WHEN OR-J-MAXCONC(OR-I) > OR-BATCH-LIMIT
                          MOVE OR-BATCH-LIMIT TO OR-ROLE-CAP
                       WHEN OTHER
                          MOVE OR-J-MAXCONC(OR-I) TO OR-ROLE-CAP
                    END-EVALUATE
                 END-IF
                 MOVE 0 TO OR-ACTIVE-ROLE
                 PERFORM VARYING OR-K FROM 1 BY 1
                    UNTIL OR-K > OR-JOB-COUNT
                    IF OR-J-STATE(OR-K) = 1 AND
                       OR-J-ROLELEN(OR-K) = OR-J-ROLELEN(OR-I) AND
                       OR-J-ROLE(OR-K)(1:OR-J-ROLELEN(OR-K)) =
                       OR-J-ROLE(OR-I)(1:OR-J-ROLELEN(OR-I))
                       ADD 1 TO OR-ACTIVE-ROLE
                    END-IF
                 END-PERFORM
                 IF OR-ACTIVE-ROLE < OR-ROLE-CAP
                    PERFORM OR-START-JOB
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       OR-START-JOB.
           MOVE -1 TO OR-CHILD-IN OR-CHILD-OUT OR-CHILD-ERR
           MOVE -1 TO OR-J-IN-FD(OR-I) OR-J-OUT-FD(OR-I)
           MOVE -1 TO OR-J-ERR-FD(OR-I)
           CALL "sp_pipe" USING OR-PIPE-G RETURNING OR-RC
           IF OR-RC NOT = 0
              PERFORM OR-START-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-PIPE-FD(1) TO OR-CHILD-IN
           MOVE OR-PIPE-FD(2) TO OR-J-IN-FD(OR-I)
           CALL "sp_pipe" USING OR-PIPE-G RETURNING OR-RC
           IF OR-RC NOT = 0
              MOVE OR-J-IN-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE OR-CHILD-IN TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-IN-FD(OR-I)
              PERFORM OR-START-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-PIPE-FD(1) TO OR-J-OUT-FD(OR-I)
           MOVE OR-PIPE-FD(2) TO OR-CHILD-OUT
           CALL "sp_pipe" USING OR-PIPE-G RETURNING OR-RC
           IF OR-RC NOT = 0
              PERFORM OR-CLOSE-SPAWN-FDS
              PERFORM OR-START-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-PIPE-FD(1) TO OR-J-ERR-FD(OR-I)
           MOVE OR-PIPE-FD(2) TO OR-CHILD-ERR
           MOVE 1 TO OR-OK
           CALL "sp_set_nonblock" USING OR-J-IN-FD(OR-I) OR-OK
             RETURNING OR-RC
           MOVE 1 TO OR-OK
           CALL "sp_set_nonblock" USING OR-J-OUT-FD(OR-I) OR-OK
             RETURNING OR-RC
           MOVE 1 TO OR-OK
           CALL "sp_set_nonblock" USING OR-J-ERR-FD(OR-I) OR-OK
             RETURNING OR-RC
           CALL "sp_spawn" USING OR-WORKER OR-WORKERLEN OR-ARGV
             OR-ARGVLEN OR-ENV OR-ENVLEN OR-CWD OR-CWDLEN
             OR-CHILD-IN OR-CHILD-OUT OR-CHILD-ERR OR-NEWPG OR-PID
             RETURNING OR-RC
           IF OR-RC NOT = 0
              PERFORM OR-CLOSE-SPAWN-FDS
              MOVE -1 TO OR-J-IN-FD(OR-I) OR-J-OUT-FD(OR-I)
              MOVE -1 TO OR-J-ERR-FD(OR-I)
              PERFORM OR-START-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE OR-CHILD-IN TO OR-J-TMPFD
           CALL "sp_close" USING OR-J-TMPFD
           MOVE OR-CHILD-OUT TO OR-J-TMPFD
           CALL "sp_close" USING OR-J-TMPFD
           MOVE OR-CHILD-ERR TO OR-J-TMPFD
           CALL "sp_close" USING OR-J-TMPFD
           MOVE OR-PID TO OR-J-PID(OR-I)
           MOVE 1 TO OR-J-STATE(OR-I)
           MOVE 1 TO OR-J-STARTED(OR-I)
           MOVE 1 TO OR-J-BEGAN-PRESENT(OR-I)
           MOVE OR-NOW TO OR-J-BEGAN(OR-I)
           MOVE 0 TO OR-J-IN-WRITTEN(OR-I)
           MOVE 0 TO OR-J-ERR-LEN(OR-I)
           MOVE 0 TO OR-J-OUT-LEN(OR-I)
           MOVE 0 TO OR-J-DUR-PRESENT(OR-I)
           MOVE 0 TO OR-J-CODE(OR-I)
           PERFORM OR-WRITE-STDIN
           EXIT.

       OR-CLOSE-SPAWN-FDS.
           IF OR-CHILD-IN >= 0
              MOVE OR-CHILD-IN TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
           END-IF
           IF OR-CHILD-OUT >= 0
              MOVE OR-CHILD-OUT TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
           END-IF
           IF OR-CHILD-ERR >= 0
              MOVE OR-CHILD-ERR TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
           END-IF
           IF OR-J-IN-FD(OR-I) >= 0
              MOVE OR-J-IN-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-IN-FD(OR-I)
           END-IF
           IF OR-J-OUT-FD(OR-I) >= 0
              MOVE OR-J-OUT-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-OUT-FD(OR-I)
           END-IF
           IF OR-J-ERR-FD(OR-I) >= 0
              MOVE OR-J-ERR-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-ERR-FD(OR-I)
           END-IF
           EXIT.

       OR-START-FAIL.
           MOVE 2 TO OR-J-STATE(OR-I)
           MOVE -1 TO OR-J-CODE(OR-I)
           MOVE 0 TO OR-J-STARTED(OR-I)
           MOVE 0 TO OR-J-BEGAN-PRESENT(OR-I)
           MOVE 0 TO OR-J-DUR-PRESENT(OR-I)
           MOVE OR-RC TO OR-FMT-VAL
           PERFORM OR-FMT
           MOVE SPACES TO OR-STR
           STRING "start a subagent: error " FUNCTION TRIM(OR-FMT-X)
             DELIMITED BY SIZE INTO OR-STR
           END-STRING
           MOVE OR-STR(1:256) TO OR-J-START-ERR(OR-I)
           MOVE 0 TO OR-J-START-ERRLEN(OR-I)
           PERFORM VARYING OR-K FROM 256 BY -1 UNTIL OR-K < 1
              IF OR-STR(OR-K:1) NOT = SPACE
                 MOVE OR-K TO OR-J-START-ERRLEN(OR-I)
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       OR-FMT.
           MOVE OR-FMT-VAL TO OR-FMT-D
           MOVE OR-FMT-D TO OR-FMT-X
           EXIT.

       OR-REAP.
           MOVE 0 TO OR-NEWLY-FINISHED
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 1
                 MOVE OR-J-PID(OR-I) TO OR-WAIT-PID
                 MOVE 1 TO OR-WAIT-OPT
                 MOVE 0 TO OR-WAIT-STATUS
                 CALL "sp_waitpid" USING OR-WAIT-PID OR-WAIT-OPT
                   OR-WAIT-STATUS RETURNING OR-WAIT-RC
                 IF OR-WAIT-RC = OR-J-PID(OR-I)
                    CALL "sp_exit_code" USING OR-WAIT-STATUS
                      OR-EXIT-CODE RETURNING OR-RC
                    MOVE OR-EXIT-CODE TO OR-J-CODE(OR-I)
                    CALL "sp_now_ms" USING OR-NOW
                    COMPUTE OR-J-DURATION(OR-I) =
                       OR-NOW - OR-J-BEGAN(OR-I)
                    MOVE 1 TO OR-J-DUR-PRESENT(OR-I)
                    PERFORM OR-DRAIN-JOB-FDS
                    MOVE 2 TO OR-J-STATE(OR-I)
                    MOVE 1 TO OR-NEWLY-FINISHED
                 ELSE
                    IF OR-WAIT-RC < 0
                       MOVE -1 TO OR-J-CODE(OR-I)
                       CALL "sp_now_ms" USING OR-NOW
                       COMPUTE OR-J-DURATION(OR-I) =
                          OR-NOW - OR-J-BEGAN(OR-I)
                       MOVE 1 TO OR-J-DUR-PRESENT(OR-I)
                       PERFORM OR-DRAIN-JOB-FDS
                       MOVE 2 TO OR-J-STATE(OR-I)
                       MOVE 1 TO OR-NEWLY-FINISHED
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       OR-DRAIN-JOB-FDS.
           IF OR-J-IN-FD(OR-I) >= 0
              MOVE OR-J-IN-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-IN-FD(OR-I)
           END-IF
           IF OR-J-OUT-FD(OR-I) >= 0
              PERFORM OR-READ-FD-ONCE-OUT
           END-IF
           IF OR-J-ERR-FD(OR-I) >= 0
              PERFORM OR-READ-FD-ONCE-ERR
           END-IF
           IF OR-J-OUT-FD(OR-I) >= 0
              MOVE OR-J-OUT-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-OUT-FD(OR-I)
           END-IF
           IF OR-J-ERR-FD(OR-I) >= 0
              MOVE OR-J-ERR-FD(OR-I) TO OR-J-TMPFD
              CALL "sp_close" USING OR-J-TMPFD
              MOVE -1 TO OR-J-ERR-FD(OR-I)
           END-IF
           EXIT.

       OR-READ-FD-ONCE-OUT.
           MOVE 1 TO OR-READ-LOOP-FLAG
           PERFORM UNTIL OR-READ-LOOP-FLAG = 0
              MOVE 8192 TO OR-READ-LEN
              CALL "sp_read" USING OR-J-OUT-FD(OR-I) OR-READ-BUF
                OR-READ-LEN RETURNING OR-READ-RC
              EVALUATE TRUE
                 WHEN OR-READ-RC > 0
                    PERFORM OR-APPEND-OUT
                 WHEN OR-READ-RC = 0
                    MOVE -1 TO OR-J-OUT-FD(OR-I)
                    MOVE 0 TO OR-READ-LOOP-FLAG
                 WHEN OR-READ-RC = -2
                    MOVE 0 TO OR-READ-LOOP-FLAG
                 WHEN OTHER
                    MOVE -1 TO OR-J-OUT-FD(OR-I)
                    MOVE 0 TO OR-READ-LOOP-FLAG
              END-EVALUATE
           END-PERFORM
           EXIT.

       OR-READ-FD-ONCE-ERR.
           MOVE 1 TO OR-READ-LOOP-FLAG
           PERFORM UNTIL OR-READ-LOOP-FLAG = 0
              MOVE 8192 TO OR-READ-LEN
              CALL "sp_read" USING OR-J-ERR-FD(OR-I) OR-READ-BUF
                OR-READ-LEN RETURNING OR-READ-RC
              EVALUATE TRUE
                 WHEN OR-READ-RC > 0
                    PERFORM OR-APPEND-ERR
                 WHEN OR-READ-RC = 0
                    MOVE -1 TO OR-J-ERR-FD(OR-I)
                    MOVE 0 TO OR-READ-LOOP-FLAG
                 WHEN OR-READ-RC = -2
                    MOVE 0 TO OR-READ-LOOP-FLAG
                 WHEN OTHER
                    MOVE -1 TO OR-J-ERR-FD(OR-I)
                    MOVE 0 TO OR-READ-LOOP-FLAG
              END-EVALUATE
           END-PERFORM
           EXIT.

       OR-APPEND-OUT.
           IF OR-J-OUT-LEN(OR-I) < 65536
              COMPUTE OR-APPEND-LEN = OR-READ-RC
              IF OR-J-OUT-LEN(OR-I) + OR-APPEND-LEN > 65536
                 COMPUTE OR-APPEND-LEN =
                    65536 - OR-J-OUT-LEN(OR-I)
              END-IF
              IF OR-APPEND-LEN > 0
                 MOVE OR-READ-BUF(1:OR-APPEND-LEN)
                   TO OR-J-OUT-BUF(OR-I)(OR-J-OUT-LEN(OR-I) + 1:
                      OR-APPEND-LEN)
                 ADD OR-APPEND-LEN TO OR-J-OUT-LEN(OR-I)
              END-IF
           END-IF
           EXIT.

       OR-APPEND-ERR.
           IF OR-J-ERR-LEN(OR-I) < 4096
              COMPUTE OR-APPEND-LEN = OR-READ-RC
              IF OR-J-ERR-LEN(OR-I) + OR-APPEND-LEN > 4096
                 COMPUTE OR-APPEND-LEN = 4096 - OR-J-ERR-LEN(OR-I)
              END-IF
              IF OR-APPEND-LEN > 0
                 MOVE OR-READ-BUF(1:OR-APPEND-LEN)
                   TO OR-J-ERR-BUF(OR-I)(OR-J-ERR-LEN(OR-I) + 1:
                      OR-APPEND-LEN)
                 ADD OR-APPEND-LEN TO OR-J-ERR-LEN(OR-I)
              END-IF
           END-IF
           EXIT.

       OR-WRITE-STDIN.
           IF OR-J-IN-FD(OR-I) < 0
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO OR-WRITE-LOOP-FLAG
           PERFORM UNTIL OR-WRITE-LOOP-FLAG = 0
              COMPUTE OR-REMAIN = OR-J-POOL-LEN(OR-I) -
                 OR-J-IN-WRITTEN(OR-I)
              IF OR-REMAIN <= 0
                 MOVE OR-J-IN-FD(OR-I) TO OR-J-TMPFD
                 CALL "sp_close" USING OR-J-TMPFD
                 MOVE -1 TO OR-J-IN-FD(OR-I)
                 MOVE 0 TO OR-WRITE-LOOP-FLAG
              ELSE
                 MOVE 8192 TO OR-WRITE-LEN
                 IF OR-REMAIN < OR-WRITE-LEN
                    MOVE OR-REMAIN TO OR-WRITE-LEN
                 END-IF
                 MOVE OR-POOL(OR-J-POOL-OFF(OR-I) +
                    OR-J-IN-WRITTEN(OR-I):OR-WRITE-LEN)
                   TO OR-READ-BUF(1:OR-WRITE-LEN)
                 CALL "sp_write" USING OR-J-IN-FD(OR-I) OR-READ-BUF
                   OR-WRITE-LEN RETURNING OR-WRITE-RC
                 EVALUATE TRUE
                    WHEN OR-WRITE-RC > 0
                       ADD OR-WRITE-RC TO OR-J-IN-WRITTEN(OR-I)
                    WHEN OR-WRITE-RC = -2
                       MOVE 0 TO OR-WRITE-LOOP-FLAG
                    WHEN OTHER
                       MOVE OR-J-IN-FD(OR-I) TO OR-J-TMPFD
                       CALL "sp_close" USING OR-J-TMPFD
                       MOVE -1 TO OR-J-IN-FD(OR-I)
                       MOVE 0 TO OR-WRITE-LOOP-FLAG
                 END-EVALUATE
              END-IF
           END-PERFORM
           EXIT.

       OR-CHECK-ALL-DONE.
           MOVE 1 TO OR-ALL-DONE
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) NOT = 2
                 MOVE 0 TO OR-ALL-DONE
              END-IF
           END-PERFORM
           EXIT.

       OR-CHECK-QUEUED.
           MOVE 0 TO OR-HAS-QUEUED
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 0
                 MOVE 1 TO OR-HAS-QUEUED
              END-IF
           END-PERFORM
           EXIT.

       OR-REQUEST-STOP.
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 0
                 MOVE 2 TO OR-J-STATE(OR-I)
                 MOVE -1 TO OR-J-CODE(OR-I)
                 MOVE 0 TO OR-J-STARTED(OR-I)
                 MOVE 0 TO OR-J-BEGAN-PRESENT(OR-I)
                 MOVE 0 TO OR-J-DUR-PRESENT(OR-I)
              END-IF
           END-PERFORM
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 1
                 MOVE OR-J-PID(OR-I) TO OR-WAIT-PID
                 MOVE 15 TO OR-SIG
                 CALL "sp_kill" USING OR-WAIT-PID OR-SIG RETURNING OR-RC
              END-IF
           END-PERFORM
           IF OR-ASKED = 0
              MOVE 1 TO OR-ASKED
              CALL "sp_now_ms" USING OR-ASKED-AT
           END-IF
           EXIT.

       OR-ESCALATE.
           CALL "sp_now_ms" USING OR-NOW
           COMPUTE OR-ELAPSED = OR-NOW - OR-ASKED-AT
           IF OR-ELAPSED < 8000
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 1
                 IF OR-ELAPSED >= 40000
                    PERFORM OR-KILL-JOB
                 ELSE
                    PERFORM OR-IS-RENEWING
                    IF OR-RENEWING = 0
                       PERFORM OR-KILL-JOB
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       OR-KILL-JOB.
           MOVE OR-J-PID(OR-I) TO OR-WAIT-PID
           MOVE 9 TO OR-SIG
           CALL "sp_kill" USING OR-WAIT-PID OR-SIG RETURNING OR-RC
           EXIT.

       OR-IS-RENEWING.
           MOVE 0 TO OR-RENEWING
           CALL "JOURNAL-READ" USING OR-J-DIR(OR-I)
             OR-J-DIRLEN(OR-I) OR-ERRBUF OR-TAILCODE
             OR-TAILOFF OR-TAILDET
           IF OR-ERRBUF NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING OR-RENEW-CNT
           IF OR-RENEW-CNT < 1
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-KIND" USING OR-RENEW-CNT
             OR-RENEW-KIND
           IF OR-RENEW-KIND NOT = 4
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-PAYLOAD" USING OR-RENEW-CNT OR-RAW
             OR-RAWMAX OR-RAWLEN OR-ERRBUF
           IF OR-ERRBUF NOT = SPACES OR OR-RAWLEN < 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-PARSE" USING OR-RAW OR-RAWLEN OR-RENEW-NODE
             OR-JERR OR-JERRPOS
           IF OR-RENEW-NODE = 0
              EXIT PARAGRAPH
           END-IF
           MOVE OR-RENEW-NODE TO OR-NODE
           MOVE "effect" TO OR-KEY MOVE 6 TO OR-KEYLEN
           PERFORM OR-LOOKUP-KEY
           IF OR-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE OR-CHILD TO OR-NODE
           MOVE "effect" TO OR-KEY MOVE 6 TO OR-KEYLEN
           PERFORM OR-GET-STR-KEY
           IF OR-CHILD > 0 AND OR-JERR = SPACES AND
              OR-STRLEN = 7 AND OR-STR(1:7) = "renewal"
              MOVE 1 TO OR-RENEWING
           END-IF
           EXIT.

       OR-POLL-ONCE.
           MOVE 1 TO OR-POLL-N
           MOVE OR-WAKE-RD TO OR-POLL-FDS(1)
           MOVE 1 TO OR-POLL-EVENTS(1)
           MOVE 0 TO OR-POLL-JOB(1)
           MOVE 1 TO OR-POLL-KIND(1)
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              IF OR-J-STATE(OR-I) = 1
                 IF OR-J-IN-FD(OR-I) >= 0 AND
                    OR-J-IN-WRITTEN(OR-I) < OR-J-POOL-LEN(OR-I)
                    ADD 1 TO OR-POLL-N
                    MOVE OR-J-IN-FD(OR-I) TO OR-POLL-FDS(OR-POLL-N)
                    MOVE 2 TO OR-POLL-EVENTS(OR-POLL-N)
                    MOVE OR-I TO OR-POLL-JOB(OR-POLL-N)
                    MOVE 2 TO OR-POLL-KIND(OR-POLL-N)
                 END-IF
                 IF OR-J-OUT-FD(OR-I) >= 0
                    ADD 1 TO OR-POLL-N
                    MOVE OR-J-OUT-FD(OR-I) TO OR-POLL-FDS(OR-POLL-N)
                    MOVE 1 TO OR-POLL-EVENTS(OR-POLL-N)
                    MOVE OR-I TO OR-POLL-JOB(OR-POLL-N)
                    MOVE 3 TO OR-POLL-KIND(OR-POLL-N)
                 END-IF
                 IF OR-J-ERR-FD(OR-I) >= 0
                    ADD 1 TO OR-POLL-N
                    MOVE OR-J-ERR-FD(OR-I) TO OR-POLL-FDS(OR-POLL-N)
                    MOVE 1 TO OR-POLL-EVENTS(OR-POLL-N)
                    MOVE OR-I TO OR-POLL-JOB(OR-POLL-N)
                    MOVE 4 TO OR-POLL-KIND(OR-POLL-N)
                 END-IF
              END-IF
           END-PERFORM
           IF OR-ASKED = 1
              MOVE 200 TO OR-POLL-TIMEOUT
           ELSE
              CALL "sp_now_ms" USING OR-NOW
              COMPUTE OR-ELAPSED = OR-NOW - OR-BEGAN
              COMPUTE OR-REMAIN = OR-WAIT-LIMIT - OR-ELAPSED
              EVALUATE TRUE
                 WHEN OR-REMAIN <= 0
                    MOVE 1 TO OR-POLL-TIMEOUT
                 WHEN OR-REMAIN > 60000
                    MOVE 60000 TO OR-POLL-TIMEOUT
                 WHEN OTHER
                    MOVE OR-REMAIN TO OR-POLL-TIMEOUT
              END-EVALUATE
           END-IF
           CALL "sp_poll" USING OR-POLL-FDS-G OR-POLL-EVENTS-G
             OR-POLL-N OR-POLL-TIMEOUT OR-POLL-REVS-G
             RETURNING OR-POLL-RC
           IF OR-POLL-RC <= 0
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING OR-POLL-IDX FROM 1 BY 1
              UNTIL OR-POLL-IDX > OR-POLL-N
              IF OR-POLL-REVS(OR-POLL-IDX) NOT = 0
                 MOVE OR-POLL-JOB(OR-POLL-IDX) TO OR-I
                 EVALUATE OR-POLL-KIND(OR-POLL-IDX)
                    WHEN 1
                       PERFORM OR-DRAIN-WAKE
                    WHEN 2
                       PERFORM OR-WRITE-STDIN
                    WHEN 3
                       PERFORM OR-READ-FD-ONCE-OUT
                    WHEN 4
                       PERFORM OR-READ-FD-ONCE-ERR
                 END-EVALUATE
              END-IF
           END-PERFORM
           EXIT.

       OR-DRAIN-WAKE.
           MOVE 1 TO OR-READ-LOOP-FLAG
           PERFORM UNTIL OR-READ-LOOP-FLAG = 0
              MOVE 256 TO OR-READ-LEN
              CALL "sp_read" USING OR-WAKE-RD OR-READ-BUF OR-READ-LEN
                RETURNING OR-READ-RC
              IF OR-READ-RC <= 0
                 MOVE 0 TO OR-READ-LOOP-FLAG
              END-IF
           END-PERFORM
           EXIT.

       OR-COLLECT-RESULTS.
           MOVE SPACES TO OR-CONTENT
           MOVE 14 TO OR-CONTENTLEN
           STRING '{"subagents":[' DELIMITED BY SIZE
             INTO OR-CONTENT(1:14)
           END-STRING
           MOVE 0 TO OR-REQ-TOTAL OR-SRCH-TOTAL OR-RAN-FLAG
           MOVE 0 TO OR-FINISHED-FLAG
           MOVE 0 TO OR-HAS-ERR
           MOVE SPACES TO OR-ERR-STR
           MOVE 0 TO OR-ERR-STRLEN
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > OR-JOB-COUNT
              MOVE SPACES TO OR-USE-RAW
              IF OR-J-STARTED(OR-I) = 0
                 MOVE 0 TO OR-ISSTDERR
                 IF OR-J-START-ERRLEN(OR-I) > 0
                    MOVE OR-J-START-ERR(OR-I) TO OR-USE-RAW
                    MOVE OR-J-START-ERRLEN(OR-I) TO OR-USE-RAWLEN
                 ELSE
                    STRING "stopped_by_owner: you stopped it before"
                      " execution" DELIMITED BY SIZE
                      INTO OR-USE-RAW
                    END-STRING
                    MOVE 49 TO OR-USE-RAWLEN
                 END-IF
              ELSE
                 MOVE 1 TO OR-ISSTDERR
                 IF OR-J-ERR-LEN(OR-I) > 0
                    MOVE OR-J-ERR-BUF(OR-I) TO OR-USE-RAW
                 END-IF
                 MOVE OR-J-ERR-LEN(OR-I) TO OR-USE-RAWLEN
              END-IF
              MOVE OR-J-DIR(OR-I) TO OR-CALL-DIR
              MOVE OR-J-DIRLEN(OR-I) TO OR-CALL-DIRLEN
              MOVE OR-J-BEFORE(OR-I) TO OR-CALL-BEFORE
              MOVE OR-J-NAME(OR-I) TO OR-CALL-NAME
              MOVE OR-J-NAMELEN(OR-I) TO OR-CALL-NAMELEN
              MOVE OR-J-ROLE(OR-I) TO OR-CALL-ROLE
              MOVE OR-J-ROLELEN(OR-I) TO OR-CALL-ROLELEN
              MOVE OR-J-DURATION(OR-I) TO OR-CALL-DUR
              MOVE OR-J-DUR-PRESENT(OR-I) TO OR-CALL-DURP
              CALL "SUBAGENT-RESULT" USING OR-CALL-DIR
                OR-CALL-DIRLEN OR-CALL-BEFORE
                OR-CALL-NAME OR-CALL-NAMELEN
                OR-CALL-ROLE OR-CALL-ROLELEN
                OR-USE-RAW OR-USE-RAWLEN OR-ISSTDERR
                OR-CALL-DUR OR-CALL-DURP
                OR-RES-OUT OR-RESMAX OR-RES-OUTLEN OR-RES-ERR
              IF OR-RES-ERR NOT = SPACES
                 MOVE OR-RES-ERR TO OR-FAILMSG
                 MOVE 1 TO OR-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF OR-I > 1
                 STRING "," DELIMITED BY SIZE
                   INTO OR-CONTENT(OR-CONTENTLEN + 1:1)
                 END-STRING
                 ADD 1 TO OR-CONTENTLEN
              END-IF
              MOVE OR-RES-OUT(1:OR-RES-OUTLEN)
                TO OR-RAW(1:OR-RES-OUTLEN)
              STRING OR-RES-OUT(1:OR-RES-OUTLEN) DELIMITED BY SIZE
                INTO OR-CONTENT(OR-CONTENTLEN + 1:OR-RES-OUTLEN)
              END-STRING
              ADD OR-RES-OUTLEN TO OR-CONTENTLEN
              CALL "JSON-PARSE" USING OR-RAW OR-RES-OUTLEN
                OR-JOBRES-NODE OR-JERR OR-JERRPOS
              IF OR-JOBRES-NODE = 0
                 MOVE "invalid subagent result JSON" TO OR-FAILMSG
                 MOVE 1 TO OR-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE OR-JOBRES-NODE TO OR-NODE
              MOVE "state" TO OR-KEY MOVE 5 TO OR-KEYLEN
              PERFORM OR-GET-STR-KEY
              MOVE OR-STR(1:OR-STRLEN) TO OR-STATE-STR
              MOVE OR-STRLEN TO OR-STATE-LEN
              IF OR-STATE-LEN NOT = 8 OR
                 OR-STATE-STR(1:8) NOT = "not sent"
                 MOVE 1 TO OR-RAN-FLAG
              END-IF
              IF OR-STATE-LEN = 8 AND OR-STATE-STR(1:8) = "finished"
                 MOVE 1 TO OR-FINISHED-FLAG
              END-IF
              MOVE "requests" TO OR-KEY MOVE 8 TO OR-KEYLEN
              PERFORM OR-GET-INT-KEY
              IF OR-OK = 1 AND OR-VAL > 0
                 ADD OR-VAL TO OR-REQ-TOTAL
              END-IF
              MOVE "searches" TO OR-KEY MOVE 8 TO OR-KEYLEN
              PERFORM OR-GET-INT-KEY
              IF OR-OK = 1 AND OR-VAL > 0
                 ADD OR-VAL TO OR-SRCH-TOTAL
              END-IF
           END-PERFORM
           IF OR-CONTENTLEN + 2 > OR-CONTENTMAX
              MOVE "resource_limit: content" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           STRING "]}" DELIMITED BY SIZE
             INTO OR-CONTENT(OR-CONTENTLEN + 1:2)
           END-STRING
           ADD 2 TO OR-CONTENTLEN
           IF OR-CANCELLED = 1
              MOVE "stopped_by_owner: you stopped it" TO OR-ERR-STR
              MOVE 32 TO OR-ERR-STRLEN
              MOVE 1 TO OR-HAS-ERR
           END-IF
           IF OR-CANCELLED = 0 AND OR-FINISHED-FLAG = 0
              MOVE "no_answer: no subagent finished" TO OR-ERR-STR
              MOVE 31 TO OR-ERR-STRLEN
              MOVE 1 TO OR-HAS-ERR
           END-IF
           EXIT.

       OR-EMIT.
           CALL "JSON-ESCAPE" USING OR-CONTENT OR-CONTENTLEN OR-ESC
             OR-ESCMAX OR-ESCLEN OR-JERR
           IF FUNCTION TRIM(OR-JERR) NOT = SPACES
              MOVE "cannot escape content" TO OR-FAILMSG
              MOVE 1 TO OR-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO OR-OUT
           MOVE 0 TO OR-OUTLEN
           STRING '{"content":"' DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:12)
           END-STRING
           ADD 12 TO OR-OUTLEN
           IF OR-ESCLEN > 0
              STRING OR-ESC(1:OR-ESCLEN) DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:OR-ESCLEN)
              END-STRING
              ADD OR-ESCLEN TO OR-OUTLEN
           END-IF
           STRING '","error":' DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:10)
           END-STRING
           ADD 10 TO OR-OUTLEN
           IF OR-HAS-ERR = 1
              CALL "JSON-ESCAPE" USING OR-ERR-STR OR-ERR-STRLEN OR-ESC
                OR-ESCMAX OR-ESCLEN OR-JERR
              STRING '"' DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:1)
              END-STRING
              ADD 1 TO OR-OUTLEN
              IF OR-ESCLEN > 0
                 STRING OR-ESC(1:OR-ESCLEN) DELIMITED BY SIZE
                   INTO OR-OUT(OR-OUTLEN + 1:OR-ESCLEN)
                 END-STRING
                 ADD OR-ESCLEN TO OR-OUTLEN
              END-IF
              STRING '"' DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:1)
              END-STRING
              ADD 1 TO OR-OUTLEN
           ELSE
              STRING "null" DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:4)
              END-STRING
              ADD 4 TO OR-OUTLEN
           END-IF
           IF OR-RAN-FLAG = 1
              STRING ',"ran":true,"requests":' DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:23)
              END-STRING
              ADD 23 TO OR-OUTLEN
           ELSE
              STRING ',"ran":false,"requests":' DELIMITED BY SIZE
                INTO OR-OUT(OR-OUTLEN + 1:24)
              END-STRING
              ADD 24 TO OR-OUTLEN
           END-IF
           MOVE OR-REQ-TOTAL TO OR-FMT-VAL
           PERFORM OR-FMT
           MOVE FUNCTION TRIM(OR-FMT-X) TO OR-FMT-X2
           MOVE 0 TO OR-APPEND-LEN
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > 18
              IF OR-FMT-X2(OR-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO OR-APPEND-LEN
           END-PERFORM
           STRING OR-FMT-X2(1:OR-APPEND-LEN) DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:OR-APPEND-LEN)
           END-STRING
           ADD OR-APPEND-LEN TO OR-OUTLEN
           STRING ',"searches":' DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:12)
           END-STRING
           ADD 12 TO OR-OUTLEN
           MOVE OR-SRCH-TOTAL TO OR-FMT-VAL
           PERFORM OR-FMT
           MOVE FUNCTION TRIM(OR-FMT-X) TO OR-FMT-X2
           MOVE 0 TO OR-APPEND-LEN
           PERFORM VARYING OR-I FROM 1 BY 1 UNTIL OR-I > 18
              IF OR-FMT-X2(OR-I:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO OR-APPEND-LEN
           END-PERFORM
           STRING OR-FMT-X2(1:OR-APPEND-LEN) DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:OR-APPEND-LEN)
           END-STRING
           ADD OR-APPEND-LEN TO OR-OUTLEN
           STRING "}" DELIMITED BY SIZE
             INTO OR-OUT(OR-OUTLEN + 1:1)
           END-STRING
           ADD 1 TO OR-OUTLEN
           DISPLAY OR-OUT(1:OR-OUTLEN)
           EXIT.

       END PROGRAM ORCHESTRATOR.
