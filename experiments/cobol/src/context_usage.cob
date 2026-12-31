       IDENTIFICATION DIVISION.
       PROGRAM-ID. CONTEXT-USAGE.
      * Derives context usage from journal records, finds the newest
      * command output that fits a room, and produces shortened tool
      * content with the PromptVersion V3 wording. The Rust
      * implementations in src/context_usage.rs, src/journal.rs and
      * src/prompts/runtime.rs are the behavioral authority.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 CT-MAX-BUF PIC S9(9) COMP-5 VALUE 4194304.
       01 CT-MAX-KEY PIC S9(9) COMP-5 VALUE 1024.
       01 CT-MAX-DEPTH PIC S9(9) COMP-5 VALUE 256.
       01 CT-MAX64 PIC S9(18) COMP-5 VALUE 9223372036854775807.
       01 CT-FAIL PIC S9(4) COMP-5 VALUE 0.
       01 CT-ERR PIC X(512).
       01 CT-PLOADERR PIC X(512).
       01 CT-JERR PIC X(32).
       01 CT-JERRPOS PIC S9(9) COMP-5.
       01 CT-TAILCODE PIC S9(4) COMP-5.
       01 CT-TAILOFF PIC S9(18) COMP-5.
       01 CT-TAILDETAIL PIC X(512).
       01 CT-PAYLOAD PIC X(4194304).
       01 CT-PAYLOADLEN PIC S9(9) COMP-5.
       01 CT-PAYLOADMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 CT-ROOT PIC S9(9) COMP-5.
       01 CT-NODE PIC S9(9) COMP-5.
       01 CT-CHILD PIC S9(9) COMP-5.
       01 CT-ITEM PIC S9(9) COMP-5.
       01 CT-TYPE PIC S9(9) COMP-5.
       01 CT-OK PIC S9(9) COMP-5.
       01 CT-KEY PIC X(256).
       01 CT-KEYLEN PIC S9(9) COMP-5.
       01 CT-STR PIC X(4194304).
       01 CT-STRLEN PIC S9(9) COMP-5.
       01 CT-ESC PIC X(4194304).
       01 CT-ESCLEN PIC S9(9) COMP-5.
       01 CT-ESCMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 CT-SER PIC X(4194304).
       01 CT-SERLEN PIC S9(9) COMP-5.
       01 CT-SERFAIL PIC S9(4) COMP-5.
       01 CT-LIT PIC X(1024).
       01 CT-LITLEN PIC S9(9) COMP-5.
       01 CT-NUMVAL PIC S9(18) COMP-5.
       01 CT-NUMD PIC Z(17)9.
       01 CT-NUMX PIC X(18).
       01 CT-NUMSTR PIC X(18).
       01 CT-NUMLEN PIC S9(9) COMP-5.
       01 CT-NOTICE PIC X(512).
       01 CT-NOTICELEN PIC S9(9) COMP-5.
       01 CT-NOTICEPTR PIC S9(9) COMP-5.
       01 CT-SH-PRESENT PIC S9(4) COMP-5.
       01 CT-SH-ERR PIC X(512).
       01 CT-SH-BYUSER PIC S9(4) COMP-5.
       01 CT-SH-BYTES PIC S9(18) COMP-5.
       01 CT-SH-LINES PIC S9(18) COMP-5.
       01 CT-SH-OMIT-PRESENT PIC S9(4) COMP-5.
       01 CT-SH-OMIT PIC S9(18) COMP-5.
       01 CT-SH-INLEN PIC S9(9) COMP-5.
       01 CT-SH-OUTLEN PIC S9(9) COMP-5.
       01 CT-SS-DEPTH PIC S9(9) COMP-5.
       01 CT-SS.
          05 CT-SS-ENT OCCURS 256.
             10 CT-SS-NODE PIC S9(9) COMP-5.
             10 CT-SS-TYPE PIC S9(4) COMP-5.
             10 CT-SS-COUNT PIC S9(9) COMP-5.
             10 CT-SS-IDX PIC S9(9) COMP-5.
             10 CT-SS-STARTED PIC S9(4) COMP-5.
             10 CT-SS-HASKEY PIC S9(4) COMP-5.
             10 CT-SS-KEY PIC X(1024).
             10 CT-SS-KEYLEN PIC S9(9) COMP-5.
       01 CT-TMPKEY PIC X(1024).
       01 CT-TMPKEYLEN PIC S9(9) COMP-5.
       01 CT-BESTKEY PIC X(1024).
       01 CT-BESTKEYLEN PIC S9(9) COMP-5.
       01 CT-BESTNODE PIC S9(9) COMP-5.
       01 CT-BESTFOUND PIC S9(4) COMP-5.
       01 CT-CMP-A PIC X(1024).
       01 CT-CMP-B PIC X(1024).
       01 CT-CMP-ALEN PIC S9(9) COMP-5.
       01 CT-CMP-BLEN PIC S9(9) COMP-5.
       01 CT-CMP-RES PIC S9(4) COMP-5.
       01 CT-MINLEN PIC S9(9) COMP-5.
       01 CT-I PIC S9(9) COMP-5.
       01 CT-J PIC S9(9) COMP-5.
       01 CT-K PIC S9(9) COMP-5.
       01 CT-L PIC S9(9) COMP-5.
       01 CT-CH PIC X.
       01 CT-CH2 PIC X.
       01 CT-ORD1 PIC S9(9) COMP-5.
       01 CT-ORD2 PIC S9(9) COMP-5.
       01 CT-COUNT PIC S9(9) COMP-5.
       01 CT-IDX PIC S9(9) COMP-5.
       01 CT-KIND PIC S9(4) COMP-5.
       01 CT-FIELD-PRESENT PIC S9(4) COMP-5.
       01 CT-MEASURED-PRESENT PIC S9(4) COMP-5.
       01 CT-MEASURED PIC S9(18) COMP-5.
       01 CT-ESTIMATED PIC S9(18) COMP-5.
       01 CT-OUTPUTS PIC S9(18) COMP-5.
       01 CT-REST PIC S9(18) COMP-5.
       01 CT-SAT-A PIC S9(18) COMP-5.
       01 CT-SAT-B PIC S9(18) COMP-5.
       01 CT-SAT-RES PIC S9(18) COMP-5.
       01 CT-LEN1 PIC S9(18) COMP-5.
       01 CT-LEN2 PIC S9(18) COMP-5.
       01 CT-LEN3 PIC S9(18) COMP-5.
       01 CT-VAL PIC S9(18) COMP-5.
       01 CT-VAL2 PIC S9(18) COMP-5.
       01 CT-PRESENT PIC S9(4) COMP-5.
       01 CT-BEFORE PIC S9(18) COMP-5.
       01 CT-SHORT-FOUND PIC S9(4) COMP-5.
       01 CT-SEEN PIC S9(18) COMP-5.
       01 CT-KEPT-PRESENT PIC S9(4) COMP-5.
       01 CT-KEPT-AFTER PIC S9(18) COMP-5.
       01 CT-KEPT-TOKENS PIC S9(18) COMP-5.
       01 CT-ROOM PIC S9(18) COMP-5.
       01 CT-SAVES PIC S9(18) COMP-5.
       01 CT-DONE PIC S9(4) COMP-5.
       01 CT-BOUND PIC S9(4) COMP-5.
       01 CT-SER-DONE PIC S9(4) COMP-5.
       01 CT-OUTCOME-NODE PIC S9(9) COMP-5.
       01 CT-CALLS-NODE PIC S9(9) COMP-5.
       01 CT-CALL-COUNT PIC S9(9) COMP-5.
       01 CT-CALL-IDX PIC S9(9) COMP-5.
       01 CT-FUNC-NODE PIC S9(9) COMP-5.
       01 CT-OBJCOUNT PIC S9(9) COMP-5.
       01 CT-ARRCOUNT PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-DIR PIC X(4096).
       01 L-DIRLEN PIC S9(9) COMP-5.
       01 L-MEASURED-PRESENT PIC S9(4) COMP-5.
       01 L-MEASURED PIC S9(18) COMP-5.
       01 L-ESTIMATED PIC S9(18) COMP-5.
       01 L-OUTPUTS PIC S9(18) COMP-5.
       01 L-REST PIC S9(18) COMP-5.
       01 L-ROOM PIC S9(18) COMP-5.
       01 L-PRESENT PIC S9(4) COMP-5.
       01 L-AFTER PIC S9(18) COMP-5.
       01 L-TOKENS PIC S9(18) COMP-5.
       01 L-ERR PIC X(512).
       01 L-SH-CONTENT PIC X(4194304).
       01 L-SH-CONTENTLEN PIC S9(9) COMP-5.
       01 L-SH-BYUSER PIC S9(4) COMP-5.
       01 L-SH-OUT PIC X(4194304).
       01 L-SH-OUTLEN PIC S9(9) COMP-5.
       01 L-SH-PRESENT PIC S9(4) COMP-5.
       01 L-SH-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "CONTEXT-OF-THREAD" USING L-DIR L-DIRLEN
             L-MEASURED-PRESENT L-MEASURED L-ESTIMATED L-OUTPUTS
             L-REST L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-MEASURED-PRESENT L-MEASURED L-ESTIMATED
           MOVE 0 TO L-OUTPUTS L-REST
           MOVE 0 TO CT-FAIL
           MOVE SPACES TO CT-ERR
           MOVE 0 TO CT-MEASURED-PRESENT CT-MEASURED CT-ESTIMATED
           MOVE 0 TO CT-OUTPUTS CT-REST
           IF L-DIRLEN < 0 OR L-DIRLEN > 4096
              MOVE "resource_limit: path too long" TO L-ERR
              GOBACK
           END-IF
           CALL "JOURNAL-READ" USING L-DIR L-DIRLEN L-ERR
             CT-TAILCODE CT-TAILOFF CT-TAILDETAIL
           IF L-ERR NOT = SPACES
              GOBACK
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING CT-COUNT
           MOVE 1 TO CT-IDX
           PERFORM UNTIL CT-IDX > CT-COUNT OR CT-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING CT-IDX CT-KIND
              EVALUATE CT-KIND
                 WHEN 2
                    PERFORM CT-TAKE-TERMS
                 WHEN 3
                    PERFORM CT-TAKE-SAY
                 WHEN 5
                    PERFORM CT-TAKE-RECEIPT
                 WHEN 10
                    PERFORM CT-TAKE-UNDONE
                 WHEN 11
                    PERFORM CT-TAKE-SHORTENED
              END-EVALUATE
              ADD 1 TO CT-IDX
           END-PERFORM
           IF CT-FAIL = 1
              MOVE CT-ERR TO L-ERR
              MOVE 0 TO L-MEASURED-PRESENT L-MEASURED L-ESTIMATED
              MOVE 0 TO L-OUTPUTS L-REST
              GOBACK
           END-IF
           IF CT-MEASURED-PRESENT = 1
              MOVE 1 TO L-MEASURED-PRESENT
              MOVE CT-MEASURED TO L-MEASURED
           ELSE
              MOVE 0 TO L-MEASURED-PRESENT L-MEASURED
           END-IF
           MOVE CT-ESTIMATED TO L-ESTIMATED
           MOVE CT-OUTPUTS TO L-OUTPUTS
           MOVE CT-REST TO L-REST
           GOBACK.

       ENTRY "CONTEXT-NEWEST" USING L-DIR L-DIRLEN L-ROOM
             L-PRESENT L-AFTER L-TOKENS L-ERR.
           MOVE SPACES TO L-ERR
           MOVE 0 TO L-PRESENT L-AFTER L-TOKENS
           MOVE 0 TO CT-FAIL
           MOVE SPACES TO CT-ERR
           IF L-DIRLEN < 0 OR L-DIRLEN > 4096
              MOVE "resource_limit: path too long" TO L-ERR
              GOBACK
           END-IF
           MOVE L-ROOM TO CT-ROOM
           CALL "JOURNAL-READ" USING L-DIR L-DIRLEN L-ERR
             CT-TAILCODE CT-TAILOFF CT-TAILDETAIL
           IF L-ERR NOT = SPACES
              GOBACK
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING CT-COUNT
           MOVE 0 TO CT-BEFORE CT-SEEN CT-SHORT-FOUND
           MOVE 1 TO CT-IDX
           PERFORM UNTIL CT-IDX > CT-COUNT OR CT-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING CT-IDX CT-KIND
              IF CT-KIND = 11
                 PERFORM CT-SCAN-SHORTENED
              ELSE
                 IF CT-KIND = 5
                    PERFORM CT-SCAN-MODEL-RECEIPT
                 END-IF
              END-IF
              ADD 1 TO CT-IDX
           END-PERFORM
           IF CT-FAIL = 1
              MOVE CT-ERR TO L-ERR
              GOBACK
           END-IF
           IF CT-SHORT-FOUND NOT = 1
              MOVE 0 TO CT-BEFORE
           END-IF
           MOVE 0 TO CT-KEPT-PRESENT CT-KEPT-AFTER CT-KEPT-TOKENS
           MOVE 0 TO CT-DONE CT-BOUND
           MOVE CT-COUNT TO CT-IDX
           PERFORM UNTIL CT-IDX < 1 OR CT-DONE = 1
                 OR CT-BOUND = 1 OR CT-FAIL = 1
              COMPUTE CT-VAL2 = CT-IDX - 1
              IF CT-VAL2 < CT-BEFORE
                 MOVE 1 TO CT-BOUND
              ELSE
                 CALL "JOURNAL-RECORD-KIND" USING CT-IDX CT-KIND
                 IF CT-KIND = 5
                    PERFORM CT-NEWEST-TOOL
                 END-IF
                 SUBTRACT 1 FROM CT-IDX
              END-IF
           END-PERFORM
           IF CT-FAIL = 1
              MOVE CT-ERR TO L-ERR
              GOBACK
           END-IF
      * Rust journal::newest returns Some only when an older output did
      * not fit and the loop stopped early; exhausting the records means
      * all output fits, so nothing is omitted.
           IF CT-KEPT-PRESENT = 1 AND CT-DONE = 1
              MOVE 1 TO L-PRESENT
              MOVE CT-KEPT-AFTER TO L-AFTER
              MOVE CT-KEPT-TOKENS TO L-TOKENS
           END-IF
           GOBACK.

       ENTRY "CONTEXT-SHORTENED" USING L-SH-CONTENT L-SH-CONTENTLEN
             L-SH-BYUSER L-SH-OUT L-SH-OUTLEN L-SH-PRESENT L-SH-ERR.
           MOVE SPACES TO L-SH-ERR
           MOVE 0 TO L-SH-PRESENT L-SH-OUTLEN
           IF L-SH-CONTENTLEN < 0 OR L-SH-CONTENTLEN > 4194304
              MOVE "resource_limit: content too large" TO L-SH-ERR
              GOBACK
           END-IF
           IF L-SH-CONTENTLEN > 0
              MOVE L-SH-CONTENT(1:L-SH-CONTENTLEN)
                TO CT-STR(1:L-SH-CONTENTLEN)
           END-IF
           MOVE L-SH-CONTENTLEN TO CT-STRLEN
           MOVE L-SH-BYUSER TO CT-SH-BYUSER
           PERFORM CT-SHORTEN-CORE
           IF CT-SH-ERR NOT = SPACES
              MOVE CT-SH-ERR TO L-SH-ERR
              GOBACK
           END-IF
           IF CT-SH-PRESENT = 1
              MOVE 1 TO L-SH-PRESENT
              MOVE CT-SH-OUTLEN TO L-SH-OUTLEN
              IF CT-SH-OUTLEN > 0
                 MOVE CT-SER(1:CT-SH-OUTLEN)
                   TO L-SH-OUT(1:CT-SH-OUTLEN)
              END-IF
           END-IF
           GOBACK.

       CT-LOAD-PAYLOAD.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-PLOADERR
           MOVE 0 TO CT-PAYLOADLEN
           CALL "JOURNAL-RECORD-PAYLOAD" USING CT-IDX CT-PAYLOAD
             CT-PAYLOADMAX CT-PAYLOADLEN CT-PLOADERR
           IF CT-PLOADERR NOT = SPACES
              MOVE CT-PLOADERR TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-JERR
           CALL "JSON-PARSE" USING CT-PAYLOAD CT-PAYLOADLEN
             CT-ROOT CT-JERR CT-JERRPOS
           IF CT-ROOT = 0
              MOVE SPACES TO CT-ERR
              STRING "invalid record JSON: " FUNCTION TRIM(CT-JERR)
                DELIMITED BY SIZE INTO CT-ERR
              END-STRING
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           EXIT.

       CT-LOOKUP.
           CALL "JSON-FIND" USING CT-NODE CT-KEY CT-KEYLEN
             CT-CHILD
           EXIT.

       CT-REQ-STR.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              MOVE "invalid record: missing string field" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE NOT = 3
              MOVE "invalid record: expected string" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-JERR
           MOVE 0 TO CT-STRLEN
           CALL "JSON-GET-STRING" USING CT-CHILD CT-STR CT-MAX-BUF
             CT-STRLEN CT-JERR
           IF CT-JERR NOT = SPACES
              MOVE "invalid record: string too long" TO CT-ERR
              MOVE 1 TO CT-FAIL
           END-IF
           EXIT.

       CT-OPT-STR.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-FIELD-PRESENT CT-STRLEN
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CT-TYPE NOT = 3
              MOVE "invalid record: expected string or null"
                TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-JERR
           MOVE 0 TO CT-STRLEN
           CALL "JSON-GET-STRING" USING CT-CHILD CT-STR CT-MAX-BUF
             CT-STRLEN CT-JERR
           IF CT-JERR NOT = SPACES
              MOVE "invalid record: string too long" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CT-FIELD-PRESENT
           EXIT.

       CT-OPT-INT.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-FIELD-PRESENT CT-VAL
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE = 7
              EXIT PARAGRAPH
           END-IF
           IF CT-TYPE NOT = 4
              MOVE "invalid record: expected integer or null"
                TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CT-CHILD CT-VAL CT-OK
           IF CT-OK NOT = 1 OR CT-VAL < 0
              MOVE "invalid record: invalid integer" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CT-FIELD-PRESENT
           EXIT.

       CT-REQ-OBJ.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              MOVE "invalid record: missing object field" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE NOT = 1
              MOVE "invalid record: expected object" TO CT-ERR
              MOVE 1 TO CT-FAIL
           END-IF
           EXIT.

       CT-REQ-ARR.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              MOVE "invalid record: missing array field" TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE NOT = 2
              MOVE "invalid record: expected array" TO CT-ERR
              MOVE 1 TO CT-FAIL
           END-IF
           EXIT.

       CT-SAT-ADD.
           IF CT-SAT-A >= CT-SAT-B
              IF CT-SAT-A > CT-MAX64 - CT-SAT-B
                 MOVE CT-MAX64 TO CT-SAT-RES
              ELSE
                 COMPUTE CT-SAT-RES = CT-SAT-A + CT-SAT-B
              END-IF
           ELSE
              IF CT-SAT-B > CT-MAX64 - CT-SAT-A
                 MOVE CT-MAX64 TO CT-SAT-RES
              ELSE
                 COMPUTE CT-SAT-RES = CT-SAT-A + CT-SAT-B
              END-IF
           END-IF
           EXIT.

       CT-SAT-SUB.
           IF CT-SAT-A >= CT-SAT-B
              COMPUTE CT-SAT-RES = CT-SAT-A - CT-SAT-B
           ELSE
              MOVE 0 TO CT-SAT-RES
           END-IF
           EXIT.

       CT-ADD-BYTES.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-VAL <= 0
              MOVE 0 TO CT-VAL2
           ELSE
              IF CT-VAL > CT-MAX64 - 3
                 COMPUTE CT-VAL2 = CT-MAX64 / 4
              ELSE
                 COMPUTE CT-VAL2 = (CT-VAL + 3) / 4
              END-IF
           END-IF
           MOVE CT-ESTIMATED TO CT-SAT-A
           MOVE CT-VAL2 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-ESTIMATED
           MOVE CT-REST TO CT-SAT-A
           MOVE CT-VAL2 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-REST
           EXIT.

       CT-TAKE-TERMS.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-LEN1
           MOVE CT-ROOT TO CT-NODE
           MOVE "system" TO CT-KEY
           MOVE 6 TO CT-KEYLEN
           PERFORM CT-OPT-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-FIELD-PRESENT = 1
              MOVE CT-STRLEN TO CT-LEN1
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "tool_guidance" TO CT-KEY
           MOVE 13 TO CT-KEYLEN
           PERFORM CT-OPT-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-FIELD-PRESENT = 1
              MOVE CT-LEN1 TO CT-SAT-A
              MOVE CT-STRLEN TO CT-SAT-B
              PERFORM CT-SAT-ADD
              MOVE CT-SAT-RES TO CT-LEN1
           END-IF
           IF CT-MEASURED-PRESENT = 0 AND CT-ESTIMATED = 0 AND
              CT-OUTPUTS = 0 AND CT-REST = 0
              MOVE CT-LEN1 TO CT-VAL
              PERFORM CT-ADD-BYTES
           END-IF
           IF CT-MEASURED-PRESENT = 1
              MOVE CT-ESTIMATED TO CT-SAT-A
              MOVE CT-MEASURED TO CT-SAT-B
              PERFORM CT-SAT-ADD
              MOVE CT-SAT-RES TO CT-ESTIMATED
              MOVE 0 TO CT-MEASURED-PRESENT CT-MEASURED
           END-IF
           EXIT.

       CT-TAKE-SAY.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "text" TO CT-KEY
           MOVE 4 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-STRLEN TO CT-LEN1
           MOVE CT-ROOT TO CT-NODE
           MOVE "piped" TO CT-KEY
           MOVE 5 TO CT-KEYLEN
           PERFORM CT-OPT-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-LEN2
           IF CT-FIELD-PRESENT = 1
              MOVE CT-STRLEN TO CT-LEN2
           END-IF
           MOVE CT-LEN1 TO CT-SAT-A
           MOVE CT-LEN2 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-VAL
           PERFORM CT-ADD-BYTES
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "pictures" TO CT-KEY
           MOVE 8 TO CT-KEYLEN
           PERFORM CT-LOOKUP
           IF CT-CHILD > 0
              CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
              IF CT-TYPE = 2
                 CALL "JSON-ARRAY-COUNT" USING CT-CHILD CT-CALL-COUNT
                 IF CT-CALL-COUNT > 0
                    COMPUTE CT-VAL2 = CT-CALL-COUNT * 2000
                    MOVE CT-ESTIMATED TO CT-SAT-A
                    MOVE CT-VAL2 TO CT-SAT-B
                    PERFORM CT-SAT-ADD
                    MOVE CT-SAT-RES TO CT-ESTIMATED
                    MOVE CT-OUTPUTS TO CT-SAT-A
                    MOVE CT-VAL2 TO CT-SAT-B
                    PERFORM CT-SAT-ADD
                    MOVE CT-SAT-RES TO CT-OUTPUTS
                 END-IF
              END-IF
           END-IF
           EXIT.

       CT-TAKE-UNDONE.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-LEN1
           MOVE CT-ROOT TO CT-NODE
           MOVE "files" TO CT-KEY
           MOVE 5 TO CT-KEYLEN
           PERFORM CT-REQ-ARR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-CALLS-NODE
           CALL "JSON-ARRAY-COUNT" USING CT-CALLS-NODE CT-CALL-COUNT
           PERFORM VARYING CT-CALL-IDX FROM 1 BY 1
              UNTIL CT-CALL-IDX > CT-CALL-COUNT OR CT-FAIL = 1
              CALL "JSON-ARRAY-AT" USING CT-CALLS-NODE CT-CALL-IDX
                CT-ITEM
              IF CT-ITEM = 0
                 MOVE "invalid record: missing array item" TO CT-ERR
                 MOVE 1 TO CT-FAIL
              ELSE
                 MOVE SPACES TO CT-JERR
                 MOVE 0 TO CT-STRLEN
                 CALL "JSON-GET-STRING" USING CT-ITEM CT-STR
                   CT-MAX-BUF CT-STRLEN CT-JERR
                 IF CT-JERR NOT = SPACES
                    MOVE "invalid record: string too long" TO CT-ERR
                    MOVE 1 TO CT-FAIL
                 ELSE
                    MOVE CT-LEN1 TO CT-SAT-A
                    MOVE CT-STRLEN TO CT-SAT-B
                    PERFORM CT-SAT-ADD
                    MOVE CT-SAT-RES TO CT-LEN1
                    IF CT-LEN1 > CT-MAX64 - 2
                       MOVE CT-MAX64 TO CT-LEN1
                    ELSE
                       ADD 2 TO CT-LEN1
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "asked" TO CT-KEY
           MOVE 5 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-LEN1 TO CT-SAT-A
           MOVE CT-STRLEN TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-LEN1
           IF CT-LEN1 > CT-MAX64 - 130
              MOVE CT-MAX64 TO CT-LEN1
           ELSE
              ADD 130 TO CT-LEN1
           END-IF
           MOVE CT-LEN1 TO CT-VAL
           PERFORM CT-ADD-BYTES
           EXIT.

       CT-TAKE-RECEIPT.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-OBJ
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-OUTCOME-NODE
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN = 4 AND CT-STR(1:4) = "tool"
              PERFORM CT-TAKE-TOOL
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN = 5 AND CT-STR(1:5) = "model"
              PERFORM CT-TAKE-MODEL
           END-IF
           EXIT.

       CT-TAKE-TOOL.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "content" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-STRLEN TO CT-LEN1
           MOVE CT-LEN1 TO CT-VAL
           PERFORM CT-ADD-BYTES
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
      * Rust context_usage::take shortens with by_user = true.
           MOVE 1 TO CT-SH-BYUSER
           PERFORM CT-SHORTEN-CORE
           IF CT-SH-ERR NOT = SPACES
              MOVE CT-SH-ERR TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-LEN2
           IF CT-SH-PRESENT = 1
              MOVE CT-SH-OUTLEN TO CT-LEN2
           END-IF
           MOVE CT-LEN1 TO CT-SAT-A
           MOVE CT-LEN2 TO CT-SAT-B
           PERFORM CT-SAT-SUB
           COMPUTE CT-LEN3 = CT-SAT-RES / 4
           MOVE CT-OUTPUTS TO CT-SAT-A
           MOVE CT-LEN3 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-OUTPUTS
           MOVE CT-REST TO CT-SAT-A
           MOVE CT-LEN3 TO CT-SAT-B
           PERFORM CT-SAT-SUB
           MOVE CT-SAT-RES TO CT-REST
           EXIT.

       CT-TAKE-MODEL.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "status" TO CT-KEY
           MOVE 6 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN NOT = 9 OR CT-STR(1:9) NOT = "completed"
              EXIT PARAGRAPH
           END-IF
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "text" TO CT-KEY
           MOVE 4 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-STRLEN TO CT-LEN1
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "tool_calls" TO CT-KEY
           MOVE 10 TO CT-KEYLEN
           PERFORM CT-REQ-ARR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-CALLS-NODE
           CALL "JSON-ARRAY-COUNT" USING CT-CALLS-NODE CT-CALL-COUNT
           MOVE 0 TO CT-LEN2
           PERFORM VARYING CT-CALL-IDX FROM 1 BY 1
              UNTIL CT-CALL-IDX > CT-CALL-COUNT OR CT-FAIL = 1
              CALL "JSON-ARRAY-AT" USING CT-CALLS-NODE CT-CALL-IDX
                CT-ITEM
              IF CT-ITEM = 0
                 MOVE "invalid record: missing tool call" TO CT-ERR
                 MOVE 1 TO CT-FAIL
              ELSE
                 MOVE CT-ITEM TO CT-NODE
                 MOVE "function" TO CT-KEY
                 MOVE 8 TO CT-KEYLEN
                 PERFORM CT-REQ-OBJ
                 IF CT-FAIL = 0
                    MOVE CT-CHILD TO CT-FUNC-NODE
                    MOVE CT-FUNC-NODE TO CT-NODE
                    MOVE "arguments" TO CT-KEY
                    MOVE 9 TO CT-KEYLEN
                    PERFORM CT-REQ-STR
                    IF CT-FAIL = 0
                       MOVE CT-LEN2 TO CT-SAT-A
                       MOVE CT-STRLEN TO CT-SAT-B
                       PERFORM CT-SAT-ADD
                       MOVE CT-SAT-RES TO CT-LEN2
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-LEN1 TO CT-SAT-A
           MOVE CT-LEN2 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-LEN3
           MOVE CT-LEN3 TO CT-VAL
           PERFORM CT-ADD-BYTES
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "prompt_tokens" TO CT-KEY
           MOVE 13 TO CT-KEYLEN
           PERFORM CT-OPT-INT
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-FIELD-PRESENT = 1
              MOVE CT-VAL TO CT-LEN1
              MOVE CT-OUTCOME-NODE TO CT-NODE
              MOVE "completion_tokens" TO CT-KEY
              MOVE 17 TO CT-KEYLEN
              PERFORM CT-OPT-INT
              IF CT-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF CT-FIELD-PRESENT = 1
                 MOVE 1 TO CT-PRESENT
                 MOVE CT-VAL TO CT-LEN2
              ELSE
                 MOVE 0 TO CT-PRESENT CT-LEN2
              END-IF
              MOVE CT-LEN1 TO CT-SAT-A
              MOVE CT-LEN2 TO CT-SAT-B
              PERFORM CT-SAT-ADD
              MOVE 1 TO CT-MEASURED-PRESENT
              MOVE CT-SAT-RES TO CT-MEASURED
              IF CT-PRESENT = 1
                 MOVE 0 TO CT-ESTIMATED
              ELSE
                 IF CT-LEN3 > CT-MAX64 - 3
                    COMPUTE CT-VAL2 = CT-MAX64 / 4
                 ELSE
                    COMPUTE CT-VAL2 = (CT-LEN3 + 3) / 4
                 END-IF
                 MOVE CT-VAL2 TO CT-ESTIMATED
              END-IF
           END-IF
           EXIT.

       CT-TAKE-SHORTENED.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-LEN2
           MOVE CT-ROOT TO CT-NODE
           MOVE "kept" TO CT-KEY
           MOVE 4 TO CT-KEYLEN
           PERFORM CT-LOOKUP
           IF CT-CHILD > 0
              CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
              IF CT-TYPE = 1
                 MOVE CT-CHILD TO CT-NODE
                 MOVE "tokens" TO CT-KEY
                 MOVE 6 TO CT-KEYLEN
                 PERFORM CT-OPT-INT
                 IF CT-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 IF CT-FIELD-PRESENT = 1
                    MOVE CT-VAL TO CT-LEN2
                 END-IF
              END-IF
           END-IF
           IF CT-MEASURED-PRESENT = 1
              MOVE CT-MEASURED TO CT-LEN1
              MOVE 0 TO CT-MEASURED-PRESENT CT-MEASURED
           ELSE
              MOVE 0 TO CT-LEN1
           END-IF
           MOVE CT-ESTIMATED TO CT-SAT-A
           MOVE CT-LEN1 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-LEN3
           MOVE CT-OUTPUTS TO CT-SAT-A
           MOVE CT-LEN2 TO CT-SAT-B
           PERFORM CT-SAT-SUB
           MOVE CT-SAT-RES TO CT-LEN1
           MOVE CT-LEN2 TO CT-OUTPUTS
           MOVE CT-LEN3 TO CT-SAT-A
           MOVE CT-LEN1 TO CT-SAT-B
           PERFORM CT-SAT-SUB
           MOVE CT-SAT-RES TO CT-LEN3
           MOVE CT-REST TO CT-SAT-A
           MOVE CT-LEN2 TO CT-SAT-B
           PERFORM CT-SAT-ADD
           MOVE CT-SAT-RES TO CT-LEN1
           IF CT-LEN3 >= CT-LEN1
              MOVE CT-LEN3 TO CT-ESTIMATED
           ELSE
              MOVE CT-LEN1 TO CT-ESTIMATED
           END-IF
           EXIT.

       CT-SCAN-SHORTENED.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "kept" TO CT-KEY
           MOVE 4 TO CT-KEYLEN
           PERFORM CT-LOOKUP
           COMPUTE CT-BEFORE = CT-IDX - 1
           MOVE 1 TO CT-SHORT-FOUND
           IF CT-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-NODE
           MOVE "after" TO CT-KEY
           MOVE 5 TO CT-KEYLEN
           PERFORM CT-OPT-INT
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-FIELD-PRESENT = 1 AND CT-VAL >= 0
              IF CT-VAL < CT-BEFORE
                 MOVE CT-VAL TO CT-BEFORE
              END-IF
           END-IF
           EXIT.

       CT-SCAN-MODEL-RECEIPT.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-OBJ
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-OUTCOME-NODE
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN = 5 AND CT-STR(1:5) = "model"
              COMPUTE CT-SEEN = CT-IDX - 1
           END-IF
           EXIT.

       CT-NEWEST-TOOL.
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-LOAD-PAYLOAD
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-OBJ
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-CHILD TO CT-OUTCOME-NODE
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "outcome" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN NOT = 4 OR CT-STR(1:4) NOT = "tool"
              EXIT PARAGRAPH
           END-IF
           MOVE CT-OUTCOME-NODE TO CT-NODE
           MOVE "content" TO CT-KEY
           MOVE 7 TO CT-KEYLEN
           PERFORM CT-REQ-STR
           IF CT-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-STRLEN TO CT-LEN1
           MOVE 0 TO CT-SH-BYUSER
           PERFORM CT-SHORTEN-CORE
           IF CT-SH-ERR NOT = SPACES
              MOVE CT-SH-ERR TO CT-ERR
              MOVE 1 TO CT-FAIL
              EXIT PARAGRAPH
           END-IF
           IF CT-SH-PRESENT NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-LEN1 TO CT-SAT-A
           MOVE CT-SH-OUTLEN TO CT-SAT-B
           PERFORM CT-SAT-SUB
           COMPUTE CT-SAVES = CT-SAT-RES / 4
           IF CT-KEPT-PRESENT = 0
              MOVE 1 TO CT-KEPT-PRESENT
              COMPUTE CT-KEPT-AFTER = CT-IDX - 1
              MOVE CT-SAVES TO CT-KEPT-TOKENS
              EXIT PARAGRAPH
           END-IF
           COMPUTE CT-VAL2 = CT-IDX - 1
           IF CT-VAL2 > CT-SEEN
              MOVE CT-VAL2 TO CT-KEPT-AFTER
              MOVE CT-KEPT-TOKENS TO CT-SAT-A
              MOVE CT-SAVES TO CT-SAT-B
              PERFORM CT-SAT-ADD
              MOVE CT-SAT-RES TO CT-KEPT-TOKENS
              EXIT PARAGRAPH
           END-IF
           MOVE CT-KEPT-TOKENS TO CT-SAT-A
           MOVE CT-SAVES TO CT-SAT-B
           PERFORM CT-SAT-ADD
           IF CT-SAT-RES <= CT-ROOM
              MOVE CT-VAL2 TO CT-KEPT-AFTER
              MOVE CT-SAT-RES TO CT-KEPT-TOKENS
           ELSE
              MOVE 1 TO CT-DONE
           END-IF
           EXIT.

       CT-SHORTEN-CORE.
           MOVE 0 TO CT-SH-PRESENT CT-SH-OUTLEN
           MOVE 0 TO CT-SH-OMIT-PRESENT CT-SH-OMIT
           MOVE SPACES TO CT-SH-ERR CT-JERR
           MOVE CT-STRLEN TO CT-SH-INLEN
           CALL "JSON-PARSE-LAST" USING CT-STR CT-SH-INLEN CT-ROOT
             CT-JERR CT-JERRPOS
           IF CT-ROOT = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-ROOT CT-TYPE
           IF CT-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CT-ROOT TO CT-NODE
           MOVE "output" TO CT-KEY
           MOVE 6 TO CT-KEYLEN
           PERFORM CT-LOOKUP
           IF CT-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
           IF CT-TYPE NOT = 3
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-JERR
           MOVE 0 TO CT-STRLEN
           CALL "JSON-GET-STRING" USING CT-CHILD CT-STR CT-MAX-BUF
             CT-STRLEN CT-JERR
           IF CT-JERR NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN <= 300
              EXIT PARAGRAPH
           END-IF
           MOVE CT-STRLEN TO CT-SH-BYTES
           PERFORM CT-COUNT-LINES
           MOVE CT-ROOT TO CT-NODE
           MOVE "omitted_bytes" TO CT-KEY
           MOVE 13 TO CT-KEYLEN
           PERFORM CT-LOOKUP
           IF CT-CHILD > 0
              CALL "JSON-TYPE" USING CT-CHILD CT-TYPE
              IF CT-TYPE = 4
                 CALL "JSON-GET-INT" USING CT-CHILD CT-VAL CT-OK
                 IF CT-OK = 1 AND CT-VAL >= 0
                    MOVE 1 TO CT-SH-OMIT-PRESENT
                    MOVE CT-VAL TO CT-SH-OMIT
                 END-IF
              END-IF
           END-IF
           PERFORM CT-BUILD-NOTICE
           IF CT-SH-ERR NOT = SPACES
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-SERIALIZE
           IF CT-SERFAIL = 1
              IF CT-SH-ERR = SPACES
                 MOVE "resource_limit: shortened content too large"
                   TO CT-SH-ERR
              END-IF
              EXIT PARAGRAPH
           END-IF
           MOVE CT-SERLEN TO CT-SH-OUTLEN
           MOVE 1 TO CT-SH-PRESENT
           EXIT.

       CT-COUNT-LINES.
           MOVE 0 TO CT-SH-LINES
           IF CT-STRLEN <= 0
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CT-J FROM 1 BY 1
              UNTIL CT-J > CT-STRLEN
              IF CT-STR(CT-J:1) = X"0A"
                 ADD 1 TO CT-SH-LINES
              END-IF
           END-PERFORM
           IF CT-STR(CT-STRLEN:1) NOT = X"0A"
              ADD 1 TO CT-SH-LINES
           END-IF
           EXIT.

       CT-BUILD-NOTICE.
           MOVE SPACES TO CT-NOTICE
           MOVE 1 TO CT-NOTICEPTR
           STRING "[from Skein: " DELIMITED BY SIZE
             INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
           END-STRING
           MOVE CT-SH-LINES TO CT-NUMVAL
           PERFORM CT-FMT-NUM
           STRING CT-NUMSTR(1:CT-NUMLEN) DELIMITED BY SIZE
             INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
           END-STRING
           STRING " lines, " DELIMITED BY SIZE
             INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
           END-STRING
           MOVE CT-SH-BYTES TO CT-NUMVAL
           PERFORM CT-FMT-NUM
           STRING CT-NUMSTR(1:CT-NUMLEN) DELIMITED BY SIZE
             INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
           END-STRING
           STRING " bytes" DELIMITED BY SIZE
             INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
           END-STRING
           IF CT-SH-OMIT-PRESENT = 1
              STRING ", plus " DELIMITED BY SIZE
                INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
              END-STRING
              MOVE CT-SH-OMIT TO CT-NUMVAL
              PERFORM CT-FMT-NUM
              STRING CT-NUMSTR(1:CT-NUMLEN) DELIMITED BY SIZE
                INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
              END-STRING
              STRING " previously truncated bytes" DELIMITED BY SIZE
                INTO CT-NOTICE WITH POINTER CT-NOTICEPTR
              END-STRING
           END-IF
           IF CT-SH-BYUSER = 1
              STRING " omitted by the user to free context. "
                "Re-read any needed lines.]"
                DELIMITED BY SIZE INTO CT-NOTICE
                WITH POINTER CT-NOTICEPTR
              END-STRING
           ELSE
              STRING " omitted by Skein to free context. "
                "Re-read any needed lines.]"
                DELIMITED BY SIZE INTO CT-NOTICE
                WITH POINTER CT-NOTICEPTR
              END-STRING
           END-IF
           COMPUTE CT-NOTICELEN = CT-NOTICEPTR - 1
           IF CT-NOTICELEN > 512
              MOVE "resource_limit: notice too large" TO CT-SH-ERR
           END-IF
           EXIT.

       CT-TRIM-LIT.
           MOVE 0 TO CT-LITLEN
           PERFORM VARYING CT-L FROM 1024 BY -1
              UNTIL CT-L < 1
              IF CT-LIT(CT-L:1) NOT = SPACE
                 MOVE CT-L TO CT-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       CT-FMT-NUM.
           MOVE CT-NUMVAL TO CT-NUMD
           MOVE CT-NUMD TO CT-NUMX
           MOVE 0 TO CT-NUMLEN
           MOVE SPACES TO CT-NUMSTR
           MOVE 0 TO CT-J
           PERFORM VARYING CT-L FROM 1 BY 1 UNTIL CT-L > 18
              IF CT-NUMX(CT-L:1) NOT = SPACE
                 IF CT-J = 0
                    MOVE CT-L TO CT-J
                 END-IF
                 ADD 1 TO CT-NUMLEN
              END-IF
           END-PERFORM
           IF CT-NUMLEN = 0
              MOVE "0" TO CT-NUMSTR(1:1)
              MOVE 1 TO CT-NUMLEN
           ELSE
              MOVE CT-NUMX(CT-J:CT-NUMLEN)
                TO CT-NUMSTR(1:CT-NUMLEN)
           END-IF
           EXIT.

       CT-SERIALIZE.
           MOVE 0 TO CT-SERLEN CT-SS-DEPTH CT-SERFAIL
           MOVE SPACES TO CT-SER
           MOVE CT-ROOT TO CT-NODE
           PERFORM CT-SER-VALUE
           PERFORM UNTIL CT-SERFAIL = 1 OR CT-SS-DEPTH = 0
              PERFORM CT-SER-STEP
           END-PERFORM
           EXIT.

       CT-SER-VALUE.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CT-NODE CT-TYPE
           EVALUATE CT-TYPE
              WHEN 1
                 MOVE "{" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 PERFORM CT-SER-PUSH
              WHEN 2
                 MOVE "[" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 PERFORM CT-SER-PUSH
              WHEN 3
                 MOVE SPACES TO CT-JERR
                 MOVE 0 TO CT-STRLEN
                 CALL "JSON-GET-STRING" USING CT-NODE CT-STR
                   CT-MAX-BUF CT-STRLEN CT-JERR
                 IF CT-JERR NOT = SPACES
                    MOVE 1 TO CT-SERFAIL
                    MOVE "resource_limit: shortened string too large"
                      TO CT-SH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM CT-ESCAPE-STR
                 IF CT-SERFAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE '"' TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 PERFORM CT-SER-PUT-ESC
                 MOVE '"' TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
              WHEN 4
                 MOVE SPACES TO CT-JERR
                 MOVE 0 TO CT-STRLEN
                 CALL "JSON-RAW" USING CT-NODE CT-STR CT-MAX-BUF
                   CT-STRLEN CT-JERR
                 IF CT-JERR NOT = SPACES
                    MOVE 1 TO CT-SERFAIL
                    MOVE "resource_limit: shortened number too large"
                      TO CT-SH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM CT-SER-PUT-STR
              WHEN 5
                 MOVE "true" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
              WHEN 6
                 MOVE "false" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
              WHEN 7
                 MOVE "null" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
              WHEN OTHER
                 MOVE 1 TO CT-SERFAIL
                 MOVE "resource_limit: unsupported JSON type"
                   TO CT-SH-ERR
           END-EVALUATE
           EXIT.

       CT-SER-PUSH.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CT-SS-DEPTH
           IF CT-SS-DEPTH > CT-MAX-DEPTH
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: JSON nesting too deep"
                TO CT-SH-ERR
              SUBTRACT 1 FROM CT-SS-DEPTH
              EXIT PARAGRAPH
           END-IF
           MOVE CT-NODE TO CT-SS-NODE(CT-SS-DEPTH)
           MOVE CT-TYPE TO CT-SS-TYPE(CT-SS-DEPTH)
           MOVE 0 TO CT-SS-IDX(CT-SS-DEPTH)
           MOVE 0 TO CT-SS-STARTED(CT-SS-DEPTH)
           MOVE 0 TO CT-SS-HASKEY(CT-SS-DEPTH)
           MOVE 0 TO CT-SS-KEYLEN(CT-SS-DEPTH)
           MOVE SPACES TO CT-SS-KEY(CT-SS-DEPTH)
           IF CT-TYPE = 1
              CALL "JSON-OBJECT-COUNT" USING CT-NODE CT-OBJCOUNT
              MOVE CT-OBJCOUNT TO CT-SS-COUNT(CT-SS-DEPTH)
           ELSE
              CALL "JSON-ARRAY-COUNT" USING CT-NODE CT-ARRCOUNT
              MOVE CT-ARRCOUNT TO CT-SS-COUNT(CT-SS-DEPTH)
           END-IF
           EXIT.

       CT-SER-STEP.
           IF CT-SERFAIL = 1 OR CT-SS-DEPTH = 0
              EXIT PARAGRAPH
           END-IF
           IF CT-SS-TYPE(CT-SS-DEPTH) = 2
              PERFORM CT-SER-STEP-ARRAY
           ELSE
              PERFORM CT-SER-STEP-OBJECT
           END-IF
           EXIT.

       CT-SER-STEP-ARRAY.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-SS-IDX(CT-SS-DEPTH) >= CT-SS-COUNT(CT-SS-DEPTH)
              MOVE "]" TO CT-LIT
              PERFORM CT-SER-PUT-LIT
              SUBTRACT 1 FROM CT-SS-DEPTH
              EXIT PARAGRAPH
           END-IF
           IF CT-SS-STARTED(CT-SS-DEPTH) = 1
              MOVE "," TO CT-LIT
              PERFORM CT-SER-PUT-LIT
           END-IF
           MOVE 1 TO CT-SS-STARTED(CT-SS-DEPTH)
           ADD 1 TO CT-SS-IDX(CT-SS-DEPTH)
           CALL "JSON-ARRAY-AT" USING CT-SS-NODE(CT-SS-DEPTH)
             CT-SS-IDX(CT-SS-DEPTH) CT-NODE
           IF CT-NODE = 0
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: invalid JSON array"
                TO CT-SH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-SER-VALUE
           EXIT.

       CT-SER-STEP-OBJECT.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CT-SER-DONE
           PERFORM UNTIL CT-SER-DONE = 1 OR CT-SERFAIL = 1
              PERFORM CT-SER-FIND-NEXT
              IF CT-SERFAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF CT-BESTFOUND = 0
                 MOVE "}" TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 SUBTRACT 1 FROM CT-SS-DEPTH
                 MOVE 1 TO CT-SER-DONE
                 EXIT PERFORM
              END-IF
              MOVE CT-BESTKEY TO CT-SS-KEY(CT-SS-DEPTH)
              MOVE CT-BESTKEYLEN TO CT-SS-KEYLEN(CT-SS-DEPTH)
              MOVE 1 TO CT-SS-HASKEY(CT-SS-DEPTH)
              IF CT-SS-DEPTH = 1 AND CT-BESTKEYLEN = 13 AND
                 CT-BESTKEY(1:13) = "omitted_bytes"
                 CONTINUE
              ELSE
                 IF CT-SS-STARTED(CT-SS-DEPTH) = 1
                    MOVE "," TO CT-LIT
                    PERFORM CT-SER-PUT-LIT
                 END-IF
                 MOVE 1 TO CT-SS-STARTED(CT-SS-DEPTH)
                 MOVE CT-BESTKEY(1:CT-BESTKEYLEN)
                   TO CT-STR(1:CT-BESTKEYLEN)
                 MOVE CT-BESTKEYLEN TO CT-STRLEN
                 PERFORM CT-ESCAPE-STR
                 IF CT-SERFAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE '"' TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 PERFORM CT-SER-PUT-ESC
                 MOVE '":' TO CT-LIT
                 PERFORM CT-SER-PUT-LIT
                 IF CT-SS-DEPTH = 1 AND CT-BESTKEYLEN = 6 AND
                    CT-BESTKEY(1:6) = "output"
                    MOVE CT-NOTICE(1:CT-NOTICELEN)
                      TO CT-STR(1:CT-NOTICELEN)
                    MOVE CT-NOTICELEN TO CT-STRLEN
                    PERFORM CT-ESCAPE-STR
                    IF CT-SERFAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    MOVE '"' TO CT-LIT
                    PERFORM CT-SER-PUT-LIT
                    PERFORM CT-SER-PUT-ESC
                    MOVE '"' TO CT-LIT
                    PERFORM CT-SER-PUT-LIT
                 ELSE
                    MOVE CT-BESTNODE TO CT-NODE
                    PERFORM CT-SER-VALUE
                 END-IF
                 MOVE 1 TO CT-SER-DONE
              END-IF
           END-PERFORM
           EXIT.

       CT-SER-FIND-NEXT.
           MOVE 0 TO CT-BESTFOUND CT-BESTKEYLEN CT-BESTNODE
           MOVE SPACES TO CT-BESTKEY
           PERFORM VARYING CT-I FROM 1 BY 1
              UNTIL CT-I > CT-SS-COUNT(CT-SS-DEPTH)
                 OR CT-SERFAIL = 1
              CALL "JSON-OBJECT-AT" USING CT-SS-NODE(CT-SS-DEPTH)
                CT-I CT-ITEM
              IF CT-ITEM = 0
                 MOVE 1 TO CT-SERFAIL
                 MOVE "resource_limit: invalid JSON object"
                   TO CT-SH-ERR
                 EXIT PERFORM
              END-IF
              MOVE SPACES TO CT-JERR
              MOVE 0 TO CT-TMPKEYLEN
              CALL "JSON-GET-KEY" USING CT-ITEM CT-TMPKEY
                CT-MAX-KEY CT-TMPKEYLEN CT-JERR
              IF CT-JERR NOT = SPACES
                 MOVE 1 TO CT-SERFAIL
                 MOVE "resource_limit: JSON key too large"
                   TO CT-SH-ERR
                 EXIT PERFORM
              END-IF
              MOVE 1 TO CT-FIELD-PRESENT
              IF CT-SS-HASKEY(CT-SS-DEPTH) = 1
                 MOVE CT-TMPKEY TO CT-CMP-A
                 MOVE CT-TMPKEYLEN TO CT-CMP-ALEN
                 MOVE CT-SS-KEY(CT-SS-DEPTH) TO CT-CMP-B
                 MOVE CT-SS-KEYLEN(CT-SS-DEPTH) TO CT-CMP-BLEN
                 PERFORM CT-KEY-COMPARE
                 IF CT-CMP-RES <= 0
                    MOVE 0 TO CT-FIELD-PRESENT
                 END-IF
              END-IF
              IF CT-FIELD-PRESENT = 1
                 IF CT-BESTFOUND = 0
                    MOVE 1 TO CT-BESTFOUND
                    MOVE CT-TMPKEY TO CT-BESTKEY
                    MOVE CT-TMPKEYLEN TO CT-BESTKEYLEN
                    MOVE CT-ITEM TO CT-BESTNODE
                 ELSE
                    MOVE CT-TMPKEY TO CT-CMP-A
                    MOVE CT-TMPKEYLEN TO CT-CMP-ALEN
                    MOVE CT-BESTKEY TO CT-CMP-B
                    MOVE CT-BESTKEYLEN TO CT-CMP-BLEN
                    PERFORM CT-KEY-COMPARE
                    IF CT-CMP-RES < 0
                       MOVE CT-TMPKEY TO CT-BESTKEY
                       MOVE CT-TMPKEYLEN TO CT-BESTKEYLEN
                       MOVE CT-ITEM TO CT-BESTNODE
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CT-KEY-COMPARE.
           MOVE 0 TO CT-CMP-RES
           IF CT-CMP-ALEN < CT-CMP-BLEN
              MOVE CT-CMP-ALEN TO CT-MINLEN
           ELSE
              MOVE CT-CMP-BLEN TO CT-MINLEN
           END-IF
           PERFORM VARYING CT-K FROM 1 BY 1
              UNTIL CT-K > CT-MINLEN OR CT-CMP-RES NOT = 0
              MOVE CT-CMP-A(CT-K:1) TO CT-CH
              MOVE CT-CMP-B(CT-K:1) TO CT-CH2
              IF CT-CH NOT = CT-CH2
                 MOVE FUNCTION ORD(CT-CH) TO CT-ORD1
                 MOVE FUNCTION ORD(CT-CH2) TO CT-ORD2
                 IF CT-ORD1 < CT-ORD2
                    MOVE -1 TO CT-CMP-RES
                 ELSE
                    MOVE 1 TO CT-CMP-RES
                 END-IF
              END-IF
           END-PERFORM
           IF CT-CMP-RES = 0
              IF CT-CMP-ALEN < CT-CMP-BLEN
                 MOVE -1 TO CT-CMP-RES
              ELSE
                 IF CT-CMP-ALEN > CT-CMP-BLEN
                    MOVE 1 TO CT-CMP-RES
                 END-IF
              END-IF
           END-IF
           EXIT.

       CT-ESCAPE-STR.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CT-JERR
           MOVE 0 TO CT-ESCLEN
           CALL "JSON-ESCAPE" USING CT-STR CT-STRLEN CT-ESC
             CT-ESCMAX CT-ESCLEN CT-JERR
           IF CT-JERR NOT = SPACES
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: escaped string too large"
                TO CT-SH-ERR
           END-IF
           EXIT.

       CT-SER-PUT-LIT.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CT-TRIM-LIT
           IF CT-SERLEN + CT-LITLEN > CT-MAX-BUF
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: shortened content too large"
                TO CT-SH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CT-LITLEN > 0
              MOVE CT-LIT(1:CT-LITLEN)
                TO CT-SER(CT-SERLEN + 1:CT-LITLEN)
              ADD CT-LITLEN TO CT-SERLEN
           END-IF
           EXIT.

       CT-SER-PUT-STR.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-SERLEN + CT-STRLEN > CT-MAX-BUF
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: shortened content too large"
                TO CT-SH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CT-STRLEN > 0
              MOVE CT-STR(1:CT-STRLEN)
                TO CT-SER(CT-SERLEN + 1:CT-STRLEN)
              ADD CT-STRLEN TO CT-SERLEN
           END-IF
           EXIT.

       CT-SER-PUT-ESC.
           IF CT-SERFAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CT-SERLEN + CT-ESCLEN > CT-MAX-BUF
              MOVE 1 TO CT-SERFAIL
              MOVE "resource_limit: shortened content too large"
                TO CT-SH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CT-ESCLEN > 0
              MOVE CT-ESC(1:CT-ESCLEN)
                TO CT-SER(CT-SERLEN + 1:CT-ESCLEN)
              ADD CT-ESCLEN TO CT-SERLEN
           END-IF
           EXIT.

       END PROGRAM CONTEXT-USAGE.
